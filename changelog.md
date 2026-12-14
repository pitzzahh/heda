# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.9.0-11] - 2026-12-14

### Changed

- A schedule pass indexes the project root instead of scanning every node for it: large projects calculate faster, with the same results

## [2.9.0-10] - 2026-12-14

Files saved by this version are migrated to PEC revision 7 when opened: a low-speed synchronous motor picked by horsepower records the 80 % power factor column (Table 4.30.14.4 note 1), and the stored terminal temperature is dropped, every termination being sized by 1.10.1.15(C)(1).

### Added

- A load records the equipment it is: hermetic motor-compressors are protected by 4.40.3.2(A), capacitor conductors sized at 135 % (4.60.1.8(A)), elevator motor conductors at 140 % (6.20.2.3(A)) and arc welders by 6.30.2; fire pump and X-ray breakers are left to the engineer
- Low-speed synchronous motors are sized at their power factor
- A nonlinear wye neutral counts as a current-carrying conductor
- A main of 1200 A or more is noted for arc-energy reduction (2.40.7.8)
- Rows say why a breaker or conductor is not sized, and exports number the row warnings and voltage-drop notes under each table and say what heda does not size

### Changed

- Breaker and conductor notes are shown apart from errors, and every finding on a breaker shows
- A computed main past the motor feeder ceiling, where no standard rating fits between load and ceiling (4.30.5.2(A)), is a note, and its conductors are sized so the main protects them (4.30.5.2(B))
- An overridden main past the motor ceiling, a service main included, is flagged where it does not protect its conductors (4.30.5.2(B), 2.30.7.1(A))
- Short-circuit impedances add as phasors, line-to-ground faults below the root take the phase-and-neutral loop, and 400Y breakers under three poles are checked against the line-to-ground fault
- A wye feeder's voltage drop includes its neutral return
- Ampere-frame choices, insulations, table power factors and the TW limit come from the engine
- The sample projects draw nothing red: their incoming sections are sized by heda on parallel sets, their general lighting runs on 20 A circuits
- Frontend dependencies updated (SvelteKit, Valibot)

### Fixed

- Sizing snaps currents and ampacities before picking a standard rating, sizes a cooking appliance circuit on its breaker rating, takes no next rating up on transformer secondary conductors, sizes a synchronous motor picked by horsepower on its own column and keeps the 15 A floor under the compressor 225 % ceiling
- The 25 % motor adder goes on each line's largest motor, through sub-panels too
- Dwelling demand factors apply to dwelling units only, a dwelling unit's area carries across its sub-panels, and one over 150 m² keeps 100 % on its sub-feeders
- A panel total rounds once, and a supply that does not match shows on the row
- The 1.10.1.17(B) arc-flash label reads frame or trip, whichever is larger, and out-of-model statuses are not exemptions
- Exports dash an unsized breaker rating, leave a non-finite phase VA cell empty and wrap notes to the sheet's width
- Voltage drop leaves the total unknown for an unlisted size and says when a run has no length
- Forms read 3P equipment in VA, give units on length, ambient, floor area and unit load, keep heat continuous, hide the Continuous box for motors and show the supplying panel's phase

## [2.9.0-9] - 2026-12-05

Files saved by this version are migrated to PEC revision 5 when opened: rows named after the dryer preset are marked as dryers.

### Added

- Conductors are sized on the load where 2.40.1.4(B) allows the next standard breaker rating up (800 A and less)
- A transformer with a primary over 1000 V protects its secondary by Table 4.50.1.3(A)
- Article 2.20 demand factors for dryers (Table 2.20.3.15, at least 5000 VA each), cooking appliances (Table 2.20.3.16), four or more fastened-in-place appliances (2.20.3.14) and receptacles outside dwellings (Table 2.20.3.5)
- A circuit's power factor sets its voltage-drop impedance by Table 10.1.1.9 Note 2
- Low-speed synchronous motors are protected at 200 % (Table 4.30.4.2 note 3)
- Short circuit shows the asymmetrical fault current (App. D Ex. D14 step 9.5)
- THHN in a rooftop raceway is flagged as a wet location (3.0.1.9, 3.10.2.1(C))

### Changed

- Transformer and generator loads on the riser are the demand-applied calculated load
- Coordination reads every device's fault current at its supply bus (2.40.2.1)
- The sample projects are PEC-compliant at the current revision
- PEC 2017 citations corrected throughout, including 1.10.1.15(C) for termination temperatures

### Fixed

- A feeder of one motor got a breaker one rating low on delta and single-phase panels
- A circuit with no breaker rating no longer gets a 2.0 mm² conductor and conduit, and a dwelling circuit over 20 A says to split the load
- Conduit fill counts the equipment grounding conductor at its own area
- The 2.30.6.10 service minimum is checked on every service, including circuits wired straight on it
- A dwelling over 150 m² keeps lighting at 100 % (2.20.3.23) when its area is split across rows
- A total voltage drop below a run without a length or listed size is shown as unknown, not left blank
- The bonding jumper stays at 12.5 % past 4000 mm²
- A custom load saves without touching Continuous, and a panel or load moves by its supply alone
- Reloading the window on a schedule page shows the schedule again
- A motor's VA is rounded to the hundredth
- The same workbook export on the same day is the same file

## [2.9.0-8] - 2026-12-02

Files saved by this version are migrated to PEC revision 4 when opened: saved circuits pick up the corrected pole counts and sizes below.

### Added

- Arc-flash hazard analysis (PEC 2017 1.3.2.1(F)(6)) by the IEEE 1584-2002 model its FPN No. 3 names: enter each panel's equipment class and clearing time, and get the incident energy, the arc-flash boundary and the Appendix H PPE category; it is printed on the sheet set
- The protection coordination study is printed on the sheet set (1.3.2.1(F)(5)), and pairs a device shared by emergency and other loads with the next downstream device (7.0.2.1(B)(5)(b)(ii))
- The sheet set has a legend, general notes and the Appendix A panel symbols
- Schedules list motor items (hp, type, FLC, LRC, phases), outlet, switch and receptacle counts per circuit, and line currents
- Load minimums of Article 2.20 Part II are checked (180 VA per yoke, Table 2.20.2.3 unit loads, 5000 VA dryers, office receptacles)
- Table 2.20.3.3 lighting demand factors are applied to feeders
- The rooftop temperature adder (3.10.2.6(B)(3)(c)) applies to branch circuits and feeders
- Service disconnect limits are checked, and the service gets the available fault current to mark on it
- Voltage drops over the 3 % and 5 % the FPNs recommend are noted
- A three-phase motor records its type
- A PV system on a feeder checks the busbar of the panel it feeds (7.5.1.12(B))

### Changed

- The Arc Flash and Coordination tabs render only the cards in view, so large projects stay fast
- Editing, snapshots, node defaults and the sheet set's text layout are faster in the engine
- The breaker interrupting rating hint asks for the rating at the circuit voltage (1.10.1.9)
- Dependencies updated, including Tauri 2.13

### Fixed

- Parallel conductor sets start at 50 mm²
- Multioutlet circuits are rated by 2.10.2.1 and 4.24.1.3(A)
- Overridden breakers are checked, motor feeders are capped, and a motor row of quantity n is sized as n motors
- An equipment grounding conductor is never larger than its circuit conductors
- Small transformer secondaries get a fuse-only limit
- A breaker needs a pole for every ungrounded conductor, including both wires of a single-phase 230 V circuit
- A small dwelling's single circuit is sized at 20 A (2.10.1.11(C)(5))
- Each service enclosure gets its own main bonding jumper, and the source loads include the largest motor's 25 %
- Voltage drop reads the effective Z column of the run's conduit
- Either-end PV connection is granted to center-fed panels only, and a ground-mounted array over 1500 V goes to Article 4.90
- Coordination may be selected by other qualified persons, as 7.0.6.3, 7.1.4.3 and 7.8.4.5 allow
- Every ambient of Table 3.10.2.6(B)(2)(a) is offered; lengths and ratings take decimals and refuse zero; an ampere frame below the trip rating is refused
- A3 sheets are refused while a load has no rating

## [2.9.0-7] - 2026-11-26

### Added

- Solar PV systems (PEC 2017 6.90): enter the system in project settings, and the riser checks it, including the dc voltage limit for where the array is (6.90.2.1), dc arc-fault protection from 80 V (6.90.2.5), and the PV and inverter circuit sizes at the PEC minimum (6.90.2.3)
- A PV connection is checked wherever it lands: on a panel's back-fed busbar by methods (1) to (5) with its labels, on a feeder with its taps, or on the supply side of the service (7.5.1.12(A))

## [2.9.0-6] - 2026-11-25

### Added

- A new project asks whether it is a dwelling of at most 50 m² (also in Settings): such a dwelling may have a one-circuit service with the PEC 2017 2.30.6.10(A) and (B) minimums, and only it may print the sheet set on A3 (PEC 2017 1.3.1.1(C))

### Changed

- On Android the app draws edge to edge, behind the status bar, the notch and the navigation bar
- Dialogs are capped to the screen height and scroll only their middle
- The riser's zoom toolbar floats over the diagram

### Fixed

- Saving replaces the file through a temp file and a rename, so a failed save never leaves a half-written file
- Leaving a project waits for edits still in flight, and asks before leaving when the silent save fails
- Voltage drop divides a run's impedance by its parallel sets and uses the current the row shows
- The bill of materials counts the main of a panel fed straight from the supply
- Coordination reads a circuit's fault current at its breaker, and a dragged move drops its documented selections
- A delta line-to-line fault counts the run once
- Service conductors keep their floor whatever the motor breaker
- Moving a panel ahead of the service disconnect recomputes the old one
- The riser prints no GEC size while a supply conductor is unsized, and sums the supply's set areas per line for it
- Derived file keys are no longer cached in memory

## [2.9.0-5] - 2026-11-20

### Added

- A Coordination tab: a panel can be marked as an emergency, legally required standby, critical operations power or critical operations data system, and the study lists every device pair PEC 2017 7.0.6.3, 7.1.4.3, 7.8.4.5 or 6.45.1.27 requires to be selectively coordinated, with the available fault current and the engineer's documented selection
- The riser shows the grounding electrode conductor and the main or system bonding jumper (PEC 2017 Table 2.50.3.17, Table 2.50.5.13(C)(1)), and a circuit with upsized conductors gets a larger EGC (PEC 2017 2.50.6.13(B))
- The load schedule export ends with a Bill of Materials sheet: conductors, EGCs, conduit, breakers and panelboards

### Fixed

- Conduits for TW wire are sized by the TW conductor areas (PEC 2017 Table 10.1.1.5)
- Riser box lines wrap to the box width instead of crossing its border
- A `.heda.txt` or `.heda.bin` file imported on Android keeps its project name
- Tab labels keep their natural width on phones, and the tab list scrolls
- Input addons stay inside their field, so drawers no longer show a scrollbar
- Schedules name a panel's supply by its distribution unit, not always "Transformer"

## [2.9.0-4] - 2026-11-20

### Added

- A Riser tab draws the single-line diagram from the project tree, with PEC symbols, pan and zoom, and saves it as an SVG
- The permit sheet set exports as one PDF: riser diagram, load schedules, voltage drop and short circuit, each sheet with the PEC 2017 1.3.2.2 title block, which is remembered per project
- Each three-phase panel shows its unbalance, and each circuit its conductors' allowable ampacity
- A motor with a nameplate current gets its overload relay sized (PEC 2017 4.30.3.2(A)(1))
- The riser checks the service transformer against its load and mains (PEC 2017 Table 4.50.1.3(B))
- An optional standby generator: its rating and the panels it carries are set in Settings, and the riser checks its size and its conductors (PEC 2017 7.2.1.4(B), 4.45.1.13)

### Changed

- Every edit and undo runs in the engine, off the window's main thread, so large projects stay responsive
- The Excel workbooks are built by the engine

### Fixed

- Phase suggestions never load a feeder's heaviest phase more
- A three-phase sub-panel shows its own VA per phase
- The Excel export writes panel totals as numbers and leaves out the supply's TOTAL row

## [2.9.0-3] - 2026-11-19

### Added

- 230 V three-phase delta systems: load schedules, calculations and the Excel export
- Preview builds say so: a Preview badge on the home screen and beside the save status, and a not-production-ready notice in Settings
- Each breaker's interrupting rating (kAIC) can be edited, and the short-circuit table shows the rating each breaker needs

### Changed

- Calculations run in a new Rust engine, which also keeps the open project across a window reload
- Every dialog has the same header band and a footer with Cancel and its action
- Save and Override stay off until something in an edit form changes

### Fixed

- Breakers, conductors, panel mains, feeders, service conductors and the service disconnect are sized to PEC 2017
- Voltage drop is computed on the unrounded run impedance
- A three-phase sub-panel carries its own phase loads to its feeder instead of an even split
- A circuit no conductor fits shows a dash for its conductor, conduit and voltage drop instead of an error text
- The override dialog no longer writes sizes nobody picked
- Paired fields in the load and panel forms line up
- The sample projects open without being converted, carry a fault source, and rate every breaker for it

## [2.9.0-2] - 2026-11-17

### Fixed

- Preview installs are offered new previews, not only stable releases

## [2.9.0-1] - 2026-11-17

### Added

- An Android app, with projects kept in app storage and files imported and exported through the system picker
- A phone and tablet layout: dialogs open as bottom drawers, the sidebar is a full-width sheet, and forms, the load schedule and settings fit narrow screens

### Fixed

- Settings switches slide their thumb instead of snapping

## [2.8.1] - 2026-11-17

### Fixed

- Popout windows are styled on Windows instead of opening unstyled

## [2.8.0] - 2026-11-17

### Added

- Three-phase wye (400Y/230 V) panels and loads, with phase-by-phase
  schedules, feeder sizing that checks the balanced and most loaded phase,
  and an action to balance single-phase circuits across A, B and C
- Three-phase motors fed line to line at 400 V, with full-load currents from
  PEC 2017 Table 4.30.14.4
- A Short Circuit tab that computes available fault current at each node and
  flags breakers rated below it
- Schedule tabs can move into their own windows and dock back, so a table can
  sit on a second screen while the sidebar keeps editing
- Recent projects on the home page, and an editable distribution unit name at
  project creation
- A Show in folder action on export and save notifications, and a save dialog
  for Excel exports on desktop so the destination is chosen up front

### Changed

- Excel exports size columns once per sheet instead of once per cell, so large
  projects no longer time out in the export worker
- The home page follows the workspace top bar and shows its branding once

### Fixed

- Breaker, conductor, heating, conduit fill and voltage drop tables follow
  PEC 2017, with old conduit overrides moved to the current raceway sizes on
  open
- Exports no longer fail with a DataCloneError after the workbook is built

## [2.7.5] - 2026-11-15

### Fixed

- Text fields, dropdowns and buttons in forms are the same height, and
  every dropdown field looks like the inputs beside it
- Dialog titles and dividers no longer sit on top of the first field
- The sidebar opens and closes smoothly, and follows the cursor when
  dragging its edge to resize it

## [2.7.4] - 2026-11-15

### Changed

- Large projects respond faster: finding, editing, copying and removing
  panels and loads no longer scans every node in the project, and a bulk
  copy or delete refreshes the schedule once instead of once per node
- Saving the session to disk folds a burst of edits into one write and
  skips a decryption step on each save

## [2.7.3] - 2026-11-15

### Fixed

- The Windows app no longer closes by itself a few seconds after it opens.
  Builds 2.7.0 to 2.7.2 were linked against the wrong system library for
  thread synchronization and crashed on launch

## [2.7.2] - 2026-11-15

### Fixed

- The update download shows its own progress panel with the size downloaded
  so far, instead of a bar squeezed into the button that could read `NaN%`
- A failed download or install offers a retry instead of hanging at 0%
- "Up to date" can be checked again without restarting the app

## [2.7.1] - 2026-11-15

### Fixed

- Linux installs from the tarball update themselves: the updater now replaces
  the `heda` binary instead of writing the `.deb` package over it, which left
  the app unable to start
- The Linux tarball is attached to the same release as the other bundles

## [2.7.0] - 2026-11-15

### Added

- Native desktop bundles on every release: macOS arm64 and Intel disk images,
  Windows MSI and NSIS installers, Linux deb/rpm plus a plain tarball of the
  native binary
- Component and unit test suite for the UI layer: overlay primitives, animation
  contracts, table columns, toast layout, and the page progress bar
- Settings now previews appearance with light/dark/system theme tiles and named
  accent swatches
- `.heda` files open and save without a password by default, sealed with a
  per-device key; an optional file password still protects files shared
  between devices
- Prompt before leaving a project with unsaved changes

### Changed

- Migrated the frontend to SvelteKit 3, Svelte 5 runes, Vite 8, Tailwind CSS 4,
  bits-ui 2, and Formisch with Valibot schemas; domain types derive from validators
- Replaced RxDB with SignalDB collections and a Stronghold-backed session store
- Replaced crypto-js with WebCrypto: `.heda` files use a v2 envelope
  (PBKDF2-SHA256 plus AES-256-GCM) sealed with a per-file password
- Rebuilt the design system in oklch with Tailwind v4 canonical utilities;
  dialogs, sheets, popovers, menus, and tooltips animate with keyframes so they
  open cleanly in every webview
- Redesigned the home page, workspace shell, sidebar, schedule tables, and dialogs
- Pinned every Tauri plugin crate to its matching npm minor release
- The desktop app runs with a content security policy and asks for access to
  project folders on demand instead of the whole home directory
- Overwriting a project file keeps a backup next to it

### Removed

- Android support: the APK job, generated Android project, and mobile capability
  are gone; releases target desktop only

### Fixed

- Page progress bar no longer sticks on after SvelteKit 3 changed `navigating`
  to an always-truthy object
- Schedule tables refresh in place instead of remounting on every edit, ending
  the dropdown flicker and making undo visible
- Toast titles and descriptions wrap instead of clipping with an ellipsis
- Sidebar toolbar aligns with the workspace header and uses single buttons
- Tree collapse carets render bold, rotate, and no longer navigate on click
- Legacy v1 `.heda` files are upgraded to the new format when opened in the
  desktop app
- Edits made while a save is writing are no longer lost
- Project names containing a slash open correctly
- Updated Rust dependencies to patch security advisories in zip, tar, time,
  tokio, bytes, ring, rand, crossbeam-channel and serde_with

## [2.6.99] - 2025-07-12

### Added

- Android build support in Tauri GitHub Actions workflow

## [2.6.90] - 2025-01-25

### Fixed

- Resolved backup system for project files during override operations
- Corrected recent projects list loading mechanism
- Improved application performance
- Fixed progress bar visibility during update downloads

### Added

- Excel export functionality for voltage drop calculations
- Automatic column width adjustment for panelboard schedule and voltage drop exports
- Enhanced user feedback system with additional toast notifications

## [1.6.62] - 2025-01-18

### Fixed

- Resolved display issue for overridden conductor size values in load schedule and voltage drop calculations.

## [1.6.61] - 2025-01-18

### Fixed

- Fixed application startup issue after updates or when installed in Program Files directory.

## [1.6.60] - 2025-01-16

### Added

- Backup old project when overriding.
- Added ability to save project files in any user folder.

### Fixed

- Improved file loading mechanism

## [1.6.53] - 2025-01-13

### Added

- Recent projects list functionality
- Project loading from recent projects list
- Save location selector for project creation

### Fixed

- Save button activation based on project changes
- GitHub Actions build configuration

## [1.5.50] - 2025-01-13

### Fixed

- Resolved project title modification to prevent overriding existing projects
- Implemented new GitHub Actions build configuration

### Added

- Implemented persistent logging system for debugging purposes

## [1.5.41] - 2025-01-11

### Changed

- Updated GitHub Actions build configuration for improved stability.

## [1.5.40] - 2025-01-11

### Fixed

- Resolved critical system error preventing application usage.
- Implemented automatic file name handling for duplicate project names.
- Restored missing plugin update functionality.
- Optimized CI/CD pipeline configuration.

## [1.4.35] - 2025-01-10

### Added

- Drag and drop functionality for panel and load reordering
- Multi-selection copy functionality for panels and loads
- Multi-selection delete functionality for panels and loads
- Project file import and export capabilities

### Fixed

- Batch operations (copy/removal) now properly support group undo/redo functionality
- Settings theme switcher functionality

## [0.4.30] - 2025-01-05

### Added

- Implemented new Settings dialog for improved application configuration
- Added multi-panel and multi-load copy preferences in Settings
- Introduced panel and load bulk copy functionality
- Integrated voltage drop calculations
- Implemented Undo & Redo system

## [0.4.29] - 2025-01-04

### Added

- Implemented hierarchy action dropdown menu
- Added selective panelboard schedule export functionality
- Introduced load visibility toggle in Unit Hierarchy

### Fixed

- Corrected load data row alignment and spacing
- Optimized Unit Hierarchy tree rendering during load schedule modifications

## [0.3.28] - 2025-01-01

### Fixed

- Resolved markdown rendering issues in changelog history
- Fixed overlapping content in panelboard schedule Excel export for complex hierarchies

## [0.3.27] - 2024-12-30

### Added

- Implemented toast notifications for Excel export operations
- Added ErrorCell component with integrated error handling for conduit and conductor size validation
- Updated application logo

### Fixed

- Prevented load creation in circuit number cells within load schedule
- Enhanced column header presentation and base column rendering logic
- Implemented proper error handling for ampacity range validation in conduit sizing
- Added descriptive error messages in sidebar header for export operations
- Improved project and unit validation messaging in sidebar header
- Corrected voltage and apparent power value positions in sidebar header
- Optimized positioning of load total calculations in sidebar header
- Resolved alignment issues for load total calculations
- Enhanced phase handling for single-phase and three-phase loads in sidebar header

## [0.3.26] - 2024-12-30

### Testing

- Internal testing of application update mechanism.

## [0.3.25] - 2024-12-29

### Added

- Implemented panelboard schedule Excel export functionality.
- Integrated automatic application update system.
- Added changelog version history tracking.

### Fixed

- Resolved application update system issues.
- Enhanced changelog history loading mechanism.

## [0.2.24] - 2024-12-27

### Fixed

- In app update automation

## [0.2.23] - 2024-12-27

### Fixed

- In app update

## [0.2.22] - 2024-12-26

### Added

- Ampere Trip override functionality
- Ampere Trip indicators in load schedule
- Equipment Grounding Conductor (EGC) size calculation
- Conductor size calculation
- Conduit size calculation
- Improved node retrieval system
- Override capabilities for EGC size, conduit, ampere frames and conductor
- Insulation selection for EGC and conductor
- Default values for kAIC, pole, conduit type, and ampere frames
- Adjustment Factor toggle in application settings
- Automatic update system

## [0.1.21] - 2024-12-20

### Added

- Ampere Trip override functionality
- Ampere Trip indicators in load schedule

### Fixed

- Load schedule heirarchy when deep copying a panel.
- Improve query performance.
- Fix incorrect increment and decrement button placement.

## [0.1.19] - 2024-12-16

### Fixed

- Inconsistent window title version indicator.

## [0.1.18] - 2024-12-16

### Changed

- Updated dependencies to address security vulnerabilities

### Added

- Hierarchy quick actions
- Quick copy panel/load actions
- Additional system improvements

### Fixed

- Supply source selection when adding panel/load using quick actions
- Prevented accidental project deletion when copying top-level unit

## [0.1.17] - 2024-12-13

## [0.1.17] - 2024-12-13

### Changed

- Updated dependencies to address security vulnerabilities.

## [0.1.16] - 2024-12-13

### Added

- Added ability to change load supply source to any load or highest unit.
- Enhanced system functionality with additional features.

### Fixed

- Corrected horsepower rating dropdown options display.

## [0.1.15] - 2024-12-12

### Added

- Added validation alert when attempting to use an existing circuit number.

### Fixed

- Resolved load context menu state persistence in hierarchy view.

## [0.1.14] - 2024-12-12

### Fixed

- Standardized icon library implementation using lucide-svelte.
- Corrected default value initialization for transformer distribution units.

### Added

- Panel total load calculation for panel suppliers
- Dynamic load type input options
- Default terminal temperature set to "Standard Temperature"

## [0.1.12] - 2024-12-10

### Fixed

- Context menu dialog now closes properly after action completion or cancellation
- Removed maximum varies limit restriction

### Added

- Distinctive hierarchy icons and labels
- Automatic field population for varies, continuous, and load type when modifying DEFAULT load descriptions

## [0.1.11] - 2024-12-9

### Added

- Implemented circuit number validation system
- Added confirmation dialogs for project, panel, and load deletion

## [0.1.10] - 2024-12-9

### Fixed

- Resolved sidebar resizing issues

## [0.1.9] - 2024-12-8

### Fixed

- Improved UI synchronization after data mutations

## [0.1.8] - 2024-12-7

### Added

- Enhanced unit form with main description field for new panels
- Integrated application icon
- Additional system improvements

## [0.1.7] - 2024-12-7

### Fixed

- Resolved deployment configuration issues

## [0.1.6] - 2024-12-7

### Fixed

- Resolved data synchronization conflicts

### Added

- Implemented hierarchy deletion functionality

## [0.1.5] - 2024-12-7

### Fixed

- Enhanced panel and load management by integrating RxDB update plugin

## [0.1.4] - 2024-12-7

### Fixed

- Resolved issues with panel and load creation functionality
- Enhanced data persistence reliability

## [0.1.3] - 2024-12-6

### Fixed

- Added comprehensive changelog documentation
- Updated Cargo.lock dependencies for improved stability

## [0.1.2] - 2024-12-6

### Fixed

- Added initial changelog documentation
- Resolved RxDB hierarchy implementation issues

## [0.0.13] - 2024-12-3

### Fixed

- Updated changelog documentation
- Implemented cross-platform deployment testing

## [0.0.11] - 2024-11-12

### Fixed

- Enhanced CI/CD pipeline configuration

## [0.0.10] - 2024-11-12

### Fixed

- Enhanced CI/CD pipeline configuration

## [0.0.9] - 2024-11-12

### Fixed

- Improved CI/CD pipeline stability and reliability

## [Unreleased]

## [0.0.8] - 2024-11-12

### Added

- Initial changelog implementation
