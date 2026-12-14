import { getSnapshotRevision } from './snapshot.js';
import { settled } from '../index.js';
import { engine } from '#lib/core/api.js';
import type { ArcFlashRow } from '#lib/types/arc-flash.js';

/** The arc-flash hazard analysis of every panel (PEC 2017 1.3.2.1(F)(6)), from the engine. */
export async function getArcFlashAsync(): Promise<ArcFlashRow[]> {
	for (;;) {
		// Pending writes answer first, so the revision read here is the one studied.
		await settled();
		const revision = getSnapshotRevision();
		const rows = await engine<ArcFlashRow[]>('arc_flash');
		// A write meanwhile makes it stale; ask again on the new revision.
		if (getSnapshotRevision() === revision) return rows;
	}
}
