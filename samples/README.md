# Sample projects

Realistic project files for trying the app out. They are not part of any
build: the web build compiles `src/`, and the desktop bundle takes only the
icons.

Open any of them with the password **`heda-sample-2026`**. They are sealed
with the file password, so they open on any machine. All six are written at
the engine's current PEC 2017 revision, in the data shape the app stores
today, so opening one converts nothing: the script refuses to write a file
that opening would still migrate. When the engine's revision moves on, rerun
the script (below) or the samples open as recalculated and unsaved.

| File                            | Project                        | Size                         |
| ------------------------------- | ------------------------------ | ---------------------------- |
| `sunrise-apartment-7a.heda`     | Sunrise Apartments, Unit 7A    | 1 panel, 3 circuits          |
| `maple-street-residence.heda`   | Maple Street Residence         | 2 panels, 12 circuits        |
| `meridian-office-building.heda` | Meridian Office Building       | 4 panels, 11 circuits        |
| `northpoint-cold-storage.heda`  | Northpoint Cold Storage        | 3 panels, 10 circuits        |
| `harborview-residences.heda`    | Harborview Residences, Tower A | 282 panels, 1,276 circuits   |
| `meridian-business-park.heda`   | Meridian Business Park         | 1,270 panels, 6,283 circuits |

The last two are the large ones: a residential tower and an office campus,
drawn the way an electrical engineer would draw them, with incoming
sections, risers, floor boards and a board per dwelling unit or tenant
suite.

## The device copies

Running `bun scripts/make-sample-files.ts` writes a `-device` copy of each
sample next to it, sealed with the key in the app's data folder. Those open
without a password, but only on the machine that made them, so they are not
in the repository. The script also rewrites the files in this folder, which
gives every file a new salt and therefore new bytes.

Every board in the samples stays inside what the app can size: its
conductor table stops at 500 mm², so feeders past one set (the Harborview
risers, the Business Park data centre and its UPS panel) run in parallel
sets, and its trip ratings stop at 6,000 A. Every circuit has a breaker
and so a conductor, as PEC 2017 asks: each EV charger is on its own branch
circuit (6.25.3.1), a dwelling's small-appliance circuit is noncontinuous so
up to 3 × 1500 VA stays on its 20 A circuit (2.10.1.11(C)(1)), and no
multioutlet circuit passes the 50 A of 2.10.2.1. The script stops on any
row whose voltage drop the engine cannot compute.

## Short-circuit data

Each sample carries its fault source, so the short-circuit table opens
computed. Homes take the pole transformer of PEC 2017 App. D Ex. D13
(100 kVA, 2.5 %); the others take the kVA their distribution unit names at
the 5 % of Ex. D14, one unit of a bank per incoming section. All sit on the
1,000 MVA grid level of D14 step 3. Every breaker's kAIC is the smallest
common catalog rating (10, 14, 18, 22, 25, 35, 42, 50, 65, 85, 100, 125,
150 or 200 kA) that covers the fault at its line side, so every row reads
OK under PEC 2017 1.10.1.9.
