import { afterEach, describe, expect, it, vi } from 'vitest';
import { deriveKey, encryptGcm } from '#lib/helpers/security/index.js';
import {
	FileDeviceKeyError,
	FileLegacyError,
	FilePasswordError,
	decryptFilePayload,
	detectFileVersion,
	packFileV2,
	packFileV3
} from './format.js';

const DEVICE_KEY = 'AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=';
const OTHER_DEVICE_KEY = '//////////////////////////////////////////w=';

// Sample v1 bytes (kept only so the refusal path tests the real shape).
const GOLDEN =
	'G7JNhp76jXwfI3zwqaaeoQ==:eb+1N45kbgXIluv1PzsA3T6mCIgRgvuNJptMBtqkBB0=:BtWa2mNahLn5SnEMiHsM5/ylnE3RmB/DYGgnsUMwK4s=';

describe('file format', () => {
	afterEach(() => vi.restoreAllMocks());

	it('detects a version without parsing the payload', async () => {
		const raw = await packFileV3({ padding: 'x'.repeat(1_000_000) }, DEVICE_KEY);
		const parse = vi.spyOn(JSON, 'parse');

		expect(detectFileVersion(raw)).toBe(3);
		expect(parse).not.toHaveBeenCalled();
	});

	it('parses only the decrypted payload', async () => {
		const raw = await packFileV3({ a: 1 }, DEVICE_KEY);
		const parse = vi.spyOn(JSON, 'parse');

		await expect(decryptFilePayload(raw, null, DEVICE_KEY)).resolves.toEqual({ a: 1 });
		expect(parse).toHaveBeenCalledTimes(1);
	});

	it('serializes the payload once when packing', async () => {
		const stringify = vi.spyOn(JSON, 'stringify');

		await packFileV3({ a: 1 }, DEVICE_KEY);

		expect(stringify).toHaveBeenCalledTimes(1);
	});

	it('detects v2 envelopes', async () => {
		expect(detectFileVersion(await packFileV2({ a: 1 }, 'pw'))).toBe(2);
	});

	it('detects legacy files and garbage as v1', () => {
		expect(detectFileVersion(GOLDEN)).toBe(1);
		expect(detectFileVersion('not-json:::')).toBe(1);
	});

	it('round-trips v2 with a password', async () => {
		const raw = await packFileV2({ a: 1 }, 'correct-horse');
		await expect(decryptFilePayload(raw, 'correct-horse')).resolves.toEqual({ a: 1 });
	});

	it('opens v2 with a stale tail from an untruncated overwrite', async () => {
		const first = await packFileV2({ a: 1, padding: 'x'.repeat(64) }, 'pw');
		const second = await packFileV2({ a: 1 }, 'pw');
		expect(second.length).toBeLessThan(first.length);
		const corrupted = second + first.slice(second.length);
		expect(detectFileVersion(corrupted)).toBe(2);
		await expect(decryptFilePayload(corrupted, 'pw')).resolves.toEqual({ a: 1 });
	});

	it('still refuses files truncated inside the envelope', async () => {
		const raw = await packFileV2({ a: 1 }, 'pw');
		await expect(decryptFilePayload(raw.slice(0, raw.length - 10), 'pw')).rejects.toBeInstanceOf(
			FileLegacyError
		);
	});

	it('seals the same data differently each time', async () => {
		const [v3_a, v3_b] = [
			await packFileV3({ a: 1 }, DEVICE_KEY),
			await packFileV3({ a: 1 }, DEVICE_KEY)
		];
		expect(v3_a).not.toBe(v3_b);
		const salt = (raw: string) => JSON.parse(raw).salt;
		const nonce = (raw: string) => JSON.parse(raw).payload.split(':')[0];
		const [v2_a, v2_b] = [await packFileV2({ a: 1 }, 'pw'), await packFileV2({ a: 1 }, 'pw')];
		expect(salt(v2_a)).not.toBe(salt(v2_b));
		expect(nonce(v2_a)).not.toBe(nonce(v2_b));
	});

	it('opens v2 only under a key of 100 000 PBKDF2 iterations', async () => {
		const salt = '00112233445566778899aabbccddeeff';
		const envelope = async (iterations: number) =>
			`{"v":2,"salt":"${salt}","payload":"${await encryptGcm('{"a":1}', await deriveKey('pw', salt, iterations))}"}`;
		await expect(decryptFilePayload(await envelope(100_000), 'pw')).resolves.toEqual({ a: 1 });
		await expect(decryptFilePayload(await envelope(1000), 'pw')).rejects.toBeInstanceOf(
			FilePasswordError
		);
	});

	it('requires a password for v2', async () => {
		const raw = await packFileV2({ a: 1 }, 'pw');
		const err = (await decryptFilePayload(raw, null).catch((e) => e)) as FilePasswordError;
		expect(err).toBeInstanceOf(FilePasswordError);
		expect(err.code).toBe('required');
	});

	it('rejects v2 with a wrong password', async () => {
		const raw = await packFileV2({ a: 1 }, 'pw');
		const err = (await decryptFilePayload(raw, 'wrong').catch((e) => e)) as FilePasswordError;
		expect(err).toBeInstanceOf(FilePasswordError);
		expect(err.code).toBe('invalid');
	});

	it('detects v3 device-encrypted envelopes', async () => {
		const raw = await packFileV3({ a: 1 }, DEVICE_KEY);
		expect(detectFileVersion(raw)).toBe(3);
		await expect(decryptFilePayload(raw, null, DEVICE_KEY)).resolves.toEqual({ a: 1 });
	});

	it('refuses v3 without a device key or with the wrong one', async () => {
		const raw = await packFileV3({ a: 1 }, DEVICE_KEY);
		await expect(decryptFilePayload(raw, null, null)).rejects.toBeInstanceOf(FileDeviceKeyError);
		await expect(decryptFilePayload(raw, null, OTHER_DEVICE_KEY)).rejects.toBeInstanceOf(
			FileDeviceKeyError
		);
	});

	it('refuses legacy files with a clear error', async () => {
		await expect(decryptFilePayload(GOLDEN, 'pw')).rejects.toBeInstanceOf(FileLegacyError);
	});
});
