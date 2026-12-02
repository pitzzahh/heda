import * as v from 'valibot';
import { PASSWORD_FIELD, PHASE_FIELD } from './shared.js';

export * from './load.js';
export * from './panel.js';
export * from './db.js';
export * from './misc.js';
export * from './settings.js';
export * from './short-circuit.js';
export * from './generator.js';
export * from './solar.js';
export * from './schedule.js';
export * from './voltage-drop.js';
export * from './file.js';
export * from './title-block.js';
export * from './coordination.js';
export * from './arc-flash.js';

export const HIGHEST_UNIT_SCHEMA = v.pipe(
	v.object({
		// A blank name falls back to the form's placeholder, "Transformer".
		distribution_unit: v.optional(
			v.pipe(
				v.string(),
				v.transform((val) => val.trim() || 'Transformer')
			),
			'Transformer'
		),
		phase: PHASE_FIELD,
		// The utility service supplies the project, so its first panel holds the service
		// disconnecting means and its PEC 2017 2.30.6.10 minimum rating.
		is_service: v.optional(v.boolean(), true),
		// A dwelling unit of at most 50 m², which heda cannot measure: PEC 2017 1.3.1.1(C)
		// (A3 sheets) and 2.30.6.10(B) (a 20 A service on one circuit) turn on it.
		small_dwelling: v.optional(v.boolean(), false),
		// Android only: desktop names the file in the save dialog. Blank means
		// "Untitled project"; unsafe characters are replaced when the file is made.
		project_name: v.optional(
			v.pipe(v.string(), v.trim(), v.maxLength(100, 'Use at most 100 characters.'))
		),
		use_password: v.optional(v.boolean(), false),
		// Optional: no password means the file uses this device's key and opens
		// without a prompt. A password is only for files that must be shared.
		password: v.optional(PASSWORD_FIELD),
		confirm_password: v.optional(v.string('Please confirm the file password.'))
	}),
	v.forward(
		v.partialCheck(
			[['password'], ['confirm_password']],
			(input) => input.password === input.confirm_password,
			'Passwords do not match.'
		),
		['confirm_password']
	),
	v.forward(
		v.partialCheck(
			[['use_password'], ['password']],
			(input) => !input.use_password || !!input.password,
			'Set a file password or turn off password protection.'
		),
		['password']
	)
);
