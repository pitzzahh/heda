import * as v from 'valibot';

/** The IEEE 1584-2002 equipment class of a panel (PEC 2017 1.3.2.1(F)(6) FPN No. 3). */
export const ARC_FLASH_EQUIPMENT_FIELD = v.picklist(['panel', 'switchgear']);

/** What the engineer gives the arc-flash analysis of a panel: its class and the clearing time,
 * s, of its protecting device from the manufacturer's trip curve; none until it is read. */
export const ARC_FLASH_INPUT_SCHEMA = v.object({
	equipment: ARC_FLASH_EQUIPMENT_FIELD,
	clearing_time: v.optional(
		v.pipe(v.number(), v.gtValue(0, 'Enter a clearing time above 0 s, or leave it blank.'))
	)
});
