# Changelog

## [5.4.0](https://github.com/shortcuts/radin/compare/v5.3.1...v5.4.0) (2026-12-31)


### Features

* **stats:** show how each task was routed and what it cost ([5b1f42d](https://github.com/shortcuts/radin/commit/5b1f42dc635671fdc53c36fbbe55cf222747cf89))
* tune radin from past runs, and plan by approach, not file count ([f5afe76](https://github.com/shortcuts/radin/commit/f5afe76c6b89c7ccb41dea22a5aae43de8bb7e48))


### Bug Fixes

* **batch:** repair what an 8-lane run hit ([1f3b23d](https://github.com/shortcuts/radin/commit/1f3b23d909445f445624adf01bc46a623f64fcaf))


### Performance Improvements

* **batch:** run a check that tasks share once, at the gate ([a5a09f6](https://github.com/shortcuts/radin/commit/a5a09f6977ae3d523d6e671b0e8079f273116bf0))

## [5.3.1](https://github.com/shortcuts/radin/compare/v5.3.0...v5.3.1) (2026-12-30)


### Bug Fixes

* **state:** start a done lane again when a blocked task becomes ready ([331471f](https://github.com/shortcuts/radin/commit/331471f3f51c9cbc0beaa6e04e3c16bf09d2257c))

## [5.3.0](https://github.com/shortcuts/radin/compare/v5.2.0...v5.3.0) (2026-12-28)


### Features

* **state:** commit a tracked .radin/ when its task lands ([1fab253](https://github.com/shortcuts/radin/commit/1fab253ddcd84e21ba650809059f62b4971ae951))


### Bug Fixes

* **batch:** run an oversized task as parallel slices ([5c5bf82](https://github.com/shortcuts/radin/commit/5c5bf82ea3226d4ae8d3fbbe8ba87ea3f169adbc))
* **state:** keep the files of a run out of git ([8c6e50d](https://github.com/shortcuts/radin/commit/8c6e50da343562f4b9ad70eaf863e86a9dcfacdf))


### Performance Improvements

* **batch:** check all ready lanes with one gate ([3c4f199](https://github.com/shortcuts/radin/commit/3c4f199e146ad9b49a507142c5a0b19c21c0f4fa))

## [5.2.0](https://github.com/shortcuts/radin/compare/v5.1.0...v5.2.0) (2026-12-28)


### Features

* **batch:** stack docs tasks on one lane with no lane gate ([d409e97](https://github.com/shortcuts/radin/commit/d409e97f27625c9064879c0f13d9609b288d3fa0))
* **record:** group epics by code area and measure the plan ([cc1fe90](https://github.com/shortcuts/radin/commit/cc1fe90c08a643f0216027603890bf3c2c0dfcf7))


### Bug Fixes

* **record:** link tasks only when one needs the other's commit ([077a4c6](https://github.com/shortcuts/radin/commit/077a4c6a68fec8d618d65d8980ed404a4f711f99))

## [5.1.0](https://github.com/shortcuts/radin/compare/v5.0.0...v5.1.0) (2026-12-26)


### Features

* **batch:** merge finished lanes while other agents work ([3c768b3](https://github.com/shortcuts/radin/commit/3c768b3ee8c8fa2e48389d4d9d01e6e6d3c298f4))

## [5.0.0](https://github.com/shortcuts/radin/compare/v4.1.0...v5.0.0) (2026-12-24)


### ⚠ BREAKING CHANGES

* `radin wire`, `radin repair` and `radin hooks` are gone. They only served this tool.

### Features

* **batch:** pick a model from three task sizes and run the full checks once, last ([3693d86](https://github.com/shortcuts/radin/commit/3693d861f4efbcbfe6e00166ab10321c3940a0f5))
* **batch:** rerun the full checks at batch end and start low tasks on the minor model ([8d135a6](https://github.com/shortcuts/radin/commit/8d135a6b5c6d61924b16ef1c13addb62efbc2548))
* better install cli ([b413a4d](https://github.com/shortcuts/radin/commit/b413a4deb171f4ddaec6157cd39af3efff4a0017))
* **install:** remove codebase-memory-mcp from machines that have it ([fb16081](https://github.com/shortcuts/radin/commit/fb1608183ee50c36202511cf279e07ab621732e3))
* remove codebase-memory-mcp ([8263259](https://github.com/shortcuts/radin/commit/8263259ef63b3fb28740a61d808ac68c9155c78d))
* **tui:** keep chains flat, show positions and live run state, filter pickers ([7baa5c2](https://github.com/shortcuts/radin/commit/7baa5c201b126ccaf9a6bc80ea676e06b8e5723b))


### Bug Fixes

* **backlog:** lock the index and refuse one it cannot read ([e8aa18f](https://github.com/shortcuts/radin/commit/e8aa18f9d45f8b6df8b4ea25590a66c4335cb08d))
* **backlog:** lock the index while a verb rewrites it ([a0e5821](https://github.com/shortcuts/radin/commit/a0e5821d49c18cfdf7692c6779a998bd61b5cfe7))
* **cli:** exit quietly when the reader closes the pipe ([fe51ac5](https://github.com/shortcuts/radin/commit/fe51ac54c12348d47ffefaaa940e77e6becab19f))
* **context:** keep hosts apart and drop false audit rows ([f625be8](https://github.com/shortcuts/radin/commit/f625be8d0553a6cbad48de6e29f7e41618d6928f))
* **install:** clear codebase-memory leftovers without a radin record ([3458b57](https://github.com/shortcuts/radin/commit/3458b574bd66ac935b504e9be83a472821dbb265))
* **install:** remove the codebase-memory skill from Codex and opencode too ([cae1d23](https://github.com/shortcuts/radin/commit/cae1d23842efbdb724fcbe8d1ea9992f3eec8bab))
* parallel worktrees task ([2f95e8e](https://github.com/shortcuts/radin/commit/2f95e8e3466514170cf8efe1344579015471dd72))
* **prompts:** remove contradictions and confirm graph caller lists ([1b7980f](https://github.com/shortcuts/radin/commit/1b7980f209fa1837bb9c51560d50238bd315beca))
* **prompts:** stop telling agents to type the rtk prefix ([ef439df](https://github.com/shortcuts/radin/commit/ef439df2bb2c4c55ca160889e74bcc28bdd93e32))
* **state:** judge the whole task range and refuse a bad SUCCESS line ([ccca705](https://github.com/shortcuts/radin/commit/ccca7057838e2426f90f45f4f5fa6eaa5456f09a))
* **state:** keep a main-checkout lane open while it has tasks ([b729756](https://github.com/shortcuts/radin/commit/b72975644d7de080dee9375271706be8d1a055d4))
* **state:** spend no attempt on a usage limit ([087f7b7](https://github.com/shortcuts/radin/commit/087f7b763de35598dccf17a5df98e7a310e4d65a))
* **state:** stop reading os.Exit( as a skipped test ([a1001f9](https://github.com/shortcuts/radin/commit/a1001f963354cb2a21be1f7925d491e8c95e2248))
* **tui:** build the task tree in one pass and lose no task ([1ce566d](https://github.com/shortcuts/radin/commit/1ce566de590fd7e5244447c07722cb08ca50dd83))
* **tui:** cap the tree indent so deep chains keep their titles ([7fcbc16](https://github.com/shortcuts/radin/commit/7fcbc161d1d4483627f77d2d69472fb0c1868b3f))
* **tui:** clear a row before painting it ([2546d51](https://github.com/shortcuts/radin/commit/2546d5135e8901bf38a2aa86949ac8d1319bb9aa))
* **tui:** end every cut row with an ellipsis ([4028f11](https://github.com/shortcuts/radin/commit/4028f11449d4e937aa465a86e26ec7b9a30708d7))
* **tui:** fit the help legend in 80 columns ([f83e877](https://github.com/shortcuts/radin/commit/f83e877cb384d2ed6f52abf047545db2e917170a))
* **tui:** ignore case beyond ASCII in the filter ([6e074af](https://github.com/shortcuts/radin/commit/6e074af18a212cf625754cb29f44413aca353d4c))
* **tui:** keep a long prompt's question and typed text on screen ([c7a8b06](https://github.com/shortcuts/radin/commit/c7a8b06b440e83ae47028874d510905628298bb9))
* **tui:** keep the cursor on the task an edit moves ([04c9ce5](https://github.com/shortcuts/radin/commit/04c9ce546f4bf80e19ea36b112f2bf4ee9631aa3))
* **tui:** mark a collapsed epic open while a filter expands it ([34612e3](https://github.com/shortcuts/radin/commit/34612e37d83de6b398d5e99bb08b7b5d6e675e82))
* **tui:** measure text per glyph, as the terminal does ([eb2399e](https://github.com/shortcuts/radin/commit/eb2399e834a16676db39031004d73f3a1b0723c9))
* **tui:** show a double-star glob as written ([28170f2](https://github.com/shortcuts/radin/commit/28170f22d92d017c6ced0d586981f2cda25234b1))
* **tui:** show the whole of a long detail ([8e97957](https://github.com/shortcuts/radin/commit/8e979576c94f9648a6993620e4cb6c03ae66affd))
* **tui:** wrap the chip line in a narrow detail pane ([673eddf](https://github.com/shortcuts/radin/commit/673eddf6c965cd947db771eb726ac457d467246c))


### Performance Improvements

* **prompts:** read the backlog through list instead of show ([71348a1](https://github.com/shortcuts/radin/commit/71348a1d07df3fb417827be9efef2a9e799f6ee8))


### Reverts

* lock the index while a verb rewrites it ([b449894](https://github.com/shortcuts/radin/commit/b4498943a4969bf9d638b8897474bcbc342906f9))

## [4.1.0](https://github.com/shortcuts/radin/compare/v4.0.0...v4.1.0) (2026-12-22)


### Features

* **audit:** flag unreasoned and irreversible rules, trim the cbm CLAUDE.md block ([af95185](https://github.com/shortcuts/radin/commit/af95185d9c7e89333e5650f0103648dfb62792a1))
* **eval:** replay landed tasks under two prompt renders ([2ebcf16](https://github.com/shortcuts/radin/commit/2ebcf168bd4ca1049bc49fe42587f26350a8ef9d))
* **learn:** mine repeated corrections across radin repos ([f45d1ca](https://github.com/shortcuts/radin/commit/f45d1cab3f015201a9aed7974cda8e50d9abc47a))
* **record:** settle every decision before logging ([149a607](https://github.com/shortcuts/radin/commit/149a6073cfd5134fa55448c1694ec9be100f7c81))
* **state:** flag commits that weaken a check ([cd00b97](https://github.com/shortcuts/radin/commit/cd00b971df59602447db0e6bcb67229d8f827a66))
* **state:** set the lane cap per repo from the CLI and the palette ([65fd061](https://github.com/shortcuts/radin/commit/65fd0610c7a1ad7dd35e427f81bd0ee64968a0c3))


### Bug Fixes

* **backlog:** ignore .radin in git on the run that creates it ([bdb5465](https://github.com/shortcuts/radin/commit/bdb54651bcdc1cd61d2e53b09f3b24b8eb16efa9))
* **install:** keep earlier hosts on --only and restore a deleted skill ([e3ce195](https://github.com/shortcuts/radin/commit/e3ce1958346ab6423b5322e94173174e6b99af1e))
* **update:** print usage on --help instead of running an update ([5abf877](https://github.com/shortcuts/radin/commit/5abf8777fe183c9ea141e764e9a374e19dfa7f06))


### Performance Improvements

* **cli:** read the repo from its files and batch git calls ([270a7e8](https://github.com/shortcuts/radin/commit/270a7e8cd6ba8325512045f475d6827a39c9fa0a))
* **gate:** run only the checks a merge reaches in the lane gate ([8983b7d](https://github.com/shortcuts/radin/commit/8983b7db7e4fd78dd104a3df2da3f1ed284ae0bc))
* **lanes:** compare the open tasks of two lanes, without the code graph ([f246ab0](https://github.com/shortcuts/radin/commit/f246ab03e692311f1c60e9b1d65f2590a0b414c0))

## [4.0.0](https://github.com/shortcuts/radin/compare/v3.5.0...v4.0.0) (2026-12-19)


### ⚠ BREAKING CHANGES

* **install:** --refresh is removed; its behavior is now the default.

### Features

* **companions:** add pstack sharpen and reframe, invoked by radin-record ([bbbab1e](https://github.com/shortcuts/radin/commit/bbbab1e2fc261c9a8c014458bf72c775aba5af07))
* display running state tui ([df92877](https://github.com/shortcuts/radin/commit/df92877d9e9c1b18bba41a7b5d8c948808338ea9))
* **install:** fetch the latest companions on every install ([96082c5](https://github.com/shortcuts/radin/commit/96082c5be2601181913135a07c1074af559f73e0))
* **lanes:** merge every task to main and fix main inside the batch ([e94101e](https://github.com/shortcuts/radin/commit/e94101ec7145c5bd6acc02074a3b2224f4a8b2ad))
* **state:** file a check entry on a pattern's second finding ([9cad9e4](https://github.com/shortcuts/radin/commit/9cad9e43beb2487ad8a47076082a8428ba5428fd))
* **state:** run the lane loop through one step verb ([3e02847](https://github.com/shortcuts/radin/commit/3e02847ccbd60666a50d7560f1a7d762b8e0517e))
* **tui:** show the backlog as a dependency tree in execution order ([e617998](https://github.com/shortcuts/radin/commit/e617998fb9d5b1c003320f47fecdee52463b35a6))


### Bug Fixes

* **host:** keep the caller's --host in nested calls ([953ce30](https://github.com/shortcuts/radin/commit/953ce30e02f42a87539e0b29331c62f7e098492b))
* **install:** name opencode.jsonc in the merge warning ([fc14aea](https://github.com/shortcuts/radin/commit/fc14aea9d0666319d3165944ac214fa9dbfa7995))
* **install:** skip opencode merge warnings when the jsonc already holds the entry ([4641b2f](https://github.com/shortcuts/radin/commit/4641b2f7330bfea0497909d7fe08e9fc50b263da))
* **install:** tick every detected host by default ([28eb845](https://github.com/shortcuts/radin/commit/28eb845a07e5406a96d1f093039895c123251c3c))
* **lanes:** resolve wip conflicts in the merge leaf and gate the session once ([f40ccab](https://github.com/shortcuts/radin/commit/f40ccab4d6b3afe4d9205ba997799d9579f2a0a7))
* **lints:** fail when an agent doc cites a missing test or file ([bf74431](https://github.com/shortcuts/radin/commit/bf74431edddb3efe03baaaae4ac351c980a94e17))
* rebase ([0a5fdb6](https://github.com/shortcuts/radin/commit/0a5fdb6233f7eed0cfe8c5bad3a15df38533f43e))

## [3.5.0](https://github.com/shortcuts/radin/compare/v3.4.0...v3.5.0) (2026-12-11)


### Features

* **doctor:** note when CLAUDE_CONFIG_DIR points outside ~/.claude ([710ea5a](https://github.com/shortcuts/radin/commit/710ea5a5a80f9cfb9f6b0ef05ef1bfb8357c0c8a))
* **hook:** check added code comments against the comment rule at write time ([ffc12ab](https://github.com/shortcuts/radin/commit/ffc12abbfe474ab1e3d821910a432f1466e38b15))
* **lanes:** run an epic's independent tracks in parallel lanes ([f37a5e9](https://github.com/shortcuts/radin/commit/f37a5e937cecd665004a022e5bb11515ebb4ce90))
* plan inside the execution leaf, add test and doc rules ([e0db015](https://github.com/shortcuts/radin/commit/e0db015f65771cb04e5a3fe17f0df48e5559e6e6))
* **prompt-audit:** delegate the pattern audit to claude-api prompt-audit and harness-audit ([649d575](https://github.com/shortcuts/radin/commit/649d5750b340df2aa56f873a4e917fccd9307365))
* **prompt-audit:** enforce rules as lints and ablate the remaining prose ([bf79364](https://github.com/shortcuts/radin/commit/bf79364a8162ab48350f5b937859133ed7ffe9c1))
* radin --version prints the installed version ([748ff83](https://github.com/shortcuts/radin/commit/748ff83153a81dd120eebbdc604c4f6015a844cf))
* **tui:** filter the list with /, open the palette with ctrl-p ([9029a9a](https://github.com/shortcuts/radin/commit/9029a9a5d82189033148d7e8eca64b0d258040bb))


### Bug Fixes

* **backlog:** read a 0-byte index as an empty backlog ([0d0ac2b](https://github.com/shortcuts/radin/commit/0d0ac2b2b5842710f2407340576ebbd26fdfd2c5))
* **batch:** repair task-status stdin, mid-run steps, scoped rank, pruned epics, report ([deb9946](https://github.com/shortcuts/radin/commit/deb994630e6dfda7eb7da1b7dd6fb0d86a0e6780))
* **doctor:** stay quiet for a CLAUDE_CONFIG_DIR alias linked to ~/.claude ([05c1c7c](https://github.com/shortcuts/radin/commit/05c1c7c0dce02325d93a8782431ccc6ee5105b59))
* **lanes:** keep the epic branch leaf-free and visible, route its queue line ([3a55008](https://github.com/shortcuts/radin/commit/3a550083705dd1426bd2cb0aa7fb05b4c27476e2))
* **lanes:** split a track once its shared dependency is done, require a judge yes for --cleared ([c513a01](https://github.com/shortcuts/radin/commit/c513a014265e7893ee89ab215e3c3391063de106))
* **overlap:** page query_graph by cursor and back off on a busy daemon ([d350074](https://github.com/shortcuts/radin/commit/d350074f8f5ee0923de6adb14e35970ac2b519aa))


### Performance Improvements

* **batch:** drop the per-task review and the overlap judge, state leaf goals ([6bdcb2a](https://github.com/shortcuts/radin/commit/6bdcb2aa5b039be6f5f61ef398b0957717a74e53))
* **batch:** stop the router retyping and narrating sub-agent results ([21ee353](https://github.com/shortcuts/radin/commit/21ee353241ad64a3ae9858aa9c6a3f6379f14b54))
* **lanes:** fast-forward lane merges and give required merge commits a chore(lanes) subject ([be22742](https://github.com/shortcuts/radin/commit/be22742625c9b2c1dead85550d539576d025dedc))
* **tui:** scroll a jump in one screen of rows, pad the detail pane ([5b87055](https://github.com/shortcuts/radin/commit/5b87055240d7053c4d62331509325944c09fba95))

## [3.4.0](https://github.com/shortcuts/radin/compare/v3.3.0...v3.4.0) (2026-11-27)


### Features

* **batch:** ask one question per open decision at batch end ([8844d48](https://github.com/shortcuts/radin/commit/8844d48fb87e92e4b8c3e2d2cf42c34ec6ca18fd))
* **lanes:** clear disjoint epics in lane-next and judge at task-file level ([093ea39](https://github.com/shortcuts/radin/commit/093ea39e0d53da0a79aba28c38c7b9749b74b1cf))
* **prompt:** show planners the unmerged lane branch of a done dependency ([25de97f](https://github.com/shortcuts/radin/commit/25de97f74c83c741edddf3ab162c481b4047f27d))
* **state:** file a prerequisite task when a leaf or plan finds one missing ([61b6eeb](https://github.com/shortcuts/radin/commit/61b6eebbe0ab6f478a02dc399cba11f91ba0ba92))
* **state:** let a dependent run on an inconclusive dependency with committed code ([b3b4cbd](https://github.com/shortcuts/radin/commit/b3b4cbded3ae6c6b5676c5d5c757927b2841dfc9))
* **state:** stop-check ends a batch when every open task is blocked ([31340b4](https://github.com/shortcuts/radin/commit/31340b44f8524d7d37ec882382336e17838ff487))


### Bug Fixes

* **batch:** park decision blocks, let planners choose, skip owner-deferred tasks ([565737c](https://github.com/shortcuts/radin/commit/565737c79cc8374aa4df424e3d60c383832246e1))
* **install:** remove the orphan ~/.radin/registry.json ([12aef02](https://github.com/shortcuts/radin/commit/12aef020446c120ad8e58977000b37260dc7f2e7))
* **plan:** make the plan review a required step before PLANNED ([1ee4d40](https://github.com/shortcuts/radin/commit/1ee4d40cb24694b9101bfbb495d6d230ae02d454))
* **prompt:** run steps behind a base-red gate step instead of stopping ([49e8fe3](https://github.com/shortcuts/radin/commit/49e8fe3d5ead35bb76a6ac6ab467afd087a8f3f5))
* remove double gate ([1641999](https://github.com/shortcuts/radin/commit/1641999ca5d0d33879f36ed750fe691f6184fd12))
* **state:** escape control characters in journal JSON ([e1f9f1a](https://github.com/shortcuts/radin/commit/e1f9f1a6df2c7b7bf8771d78c4f25e363de0245f))
* **state:** exempt shared doc and wiring files from the out-of-bounds check ([5e946ba](https://github.com/shortcuts/radin/commit/5e946bafbaeda4ad53e36becb9a0944e7435e710))
* **task-report:** skip gate-checked criteria in unproven events ([728da3b](https://github.com/shortcuts/radin/commit/728da3bdbe987ffb8d28d26408ab909b8d3dbc06))
* treat a graph gap as unknown overlap evidence ([75c8356](https://github.com/shortcuts/radin/commit/75c8356eeee970f8eeae3aabe1a3642ea950dfa6))
* warn instead of discarding work on a missing check word ([8033def](https://github.com/shortcuts/radin/commit/8033def33ee5b241f641450f843770e33c0778b5))

## [3.3.0](https://github.com/shortcuts/radin/compare/v3.2.0...v3.3.0) (2026-11-19)


### Features

* apply learnings from https://claude.dev/blog/how-the-claude-code-team-thinks-about-verification/ ([329de48](https://github.com/shortcuts/radin/commit/329de48d0b8b41b0f544b53e0cc706a6ad89b54c))
* **backlog:** add overlap verb with tiered epic evidence ([29889e8](https://github.com/shortcuts/radin/commit/29889e8cae8a42b8516341ec7705181ee9f4d26c))
* **backlog:** epic dependencies and record-time ordering ([422b916](https://github.com/shortcuts/radin/commit/422b9167d65e89e86ff3db5a95b3ee0604c4a22f))
* **backlog:** file every added task under an epic, default maintenance ([fe8dc72](https://github.com/shortcuts/radin/commit/fe8dc724da36b2b3d96693db85a00aeee1f5bf25))
* epic edit ([5d64616](https://github.com/shortcuts/radin/commit/5d6461657e722e8597b177bddd9a0fa816a89ad7))
* give radin-prompt-audit its evidence from the CLI ([6b1bd16](https://github.com/shortcuts/radin/commit/6b1bd16cc8287864fe144ea29804e64aa502085b))
* **run:** lane run loop with overlap judge, no selection or worktree questions ([ac67f16](https://github.com/shortcuts/radin/commit/ac67f16b8a8ccb86c8ee9514466ddc28bb2dbcda))
* ship radin-prompt-audit and measure the working repo's loaded context ([a491046](https://github.com/shortcuts/radin/commit/a49104697e77ee1283b6d67c929c0f57ca7cf55b))
* **skills:** follow the Agent Skills spec in the agents render ([fcc06b9](https://github.com/shortcuts/radin/commit/fcc06b9978457ca7a89276af3b4cd2eb00e5c888))
* **state:** epic triage table for loose tasks in Phase 0 ([c88fd37](https://github.com/shortcuts/radin/commit/c88fd374e8217ebf98631fb406f5d7131425272b))
* **state:** gate on main after each lane merge with fix entry and hotfix lane ([742401e](https://github.com/shortcuts/radin/commit/742401e82e89638d1146eb302204b96730884ef2))
* **state:** lane schedule, lane-cap and parallel switch ([d0d65ca](https://github.com/shortcuts/radin/commit/d0d65cad73e8684d8b4b424a934fd0d0e7de65c9))
* **state:** lane sync with main and wip parking of an unrecovered task ([60e921e](https://github.com/shortcuts/radin/commit/60e921eec7d5b91f1a65e0b7cc9c3c4d6c27a20b))
* **state:** lanes-recover queues leftover lanes and parks unverified work ([79bad5d](https://github.com/shortcuts/radin/commit/79bad5d1f4236fc1d63a54cca52ce35933f098db))
* **state:** merge queue with no-ff lane merge via the sync agent ([468c758](https://github.com/shortcuts/radin/commit/468c758893bbb82ed538f7f5431d40c723719e8c))
* **tui:** action registry with command palette and generated help ([fb454cd](https://github.com/shortcuts/radin/commit/fb454cd945e81ec77ed4ecd450f9469f3faa1043))
* **tui:** reach every backlog verb and the run-state reads ([180fa7c](https://github.com/shortcuts/radin/commit/180fa7c78592670c790089a9e51fba60543979f4))
* **tui:** render run status, meta, deps and epics in full ([19cccba](https://github.com/shortcuts/radin/commit/19cccbad4a35080d46fc1c5f8933c1bdc1fa4288))
* **tui:** run-lanes pages state lanes-view for running lanes ([07a6d4e](https://github.com/shortcuts/radin/commit/07a6d4e9ce24a64031fc9634015b0dc9dbcc83b0))


### Bug Fixes

* agents mistakes task report ([f1b5cff](https://github.com/shortcuts/radin/commit/f1b5cff376b584550bd62b62eb318747496895f5))
* **batch:** keep deferred entries out of the run ([a16edaa](https://github.com/shortcuts/radin/commit/a16edaacf0b3b144b1a7c6d083ce4d87be3aea64))
* duplicate permissions.allow ([f4fea99](https://github.com/shortcuts/radin/commit/f4fea99173621bc37ed4d8d481530535d9e70fd2))
* **install:** keep one radin Read rule per home and point cbm hooks at this machine's binary ([19d4e8d](https://github.com/shortcuts/radin/commit/19d4e8dcd77d8d938132b6ebf8954aff597e6979))
* **lanes:** reject an epic dependency cycle in lanes-init ([864cc74](https://github.com/shortcuts/radin/commit/864cc74f556b73e0fb6a119f5855f41703675b1d))
* **lanes:** say why an epic cannot start ([5e58d6c](https://github.com/shortcuts/radin/commit/5e58d6c6b4c7d85e1f5c96c5db28fed94ec9f37e))
* prevent exhaustive summary ([c515e61](https://github.com/shortcuts/radin/commit/c515e615b80da19fb62313a1782f70a4fc28fb59))
* **state:** refuse a group-set that merges wave-partition groups ([d2d6d82](https://github.com/shortcuts/radin/commit/d2d6d824b9cd314457810b2ea81a8a76b24462b6))
* teardown merge branches ([3094f72](https://github.com/shortcuts/radin/commit/3094f72b0e812d4b788e6ce8381fc0fa6798c4c9))
* test ([eada66e](https://github.com/shortcuts/radin/commit/eada66e82db214d2b3a6438f5f734f7054bb16c0))

## [3.2.0](https://github.com/shortcuts/radin/compare/v3.1.0...v3.2.0) (2026-11-10)


### Features

* **batch:** plan wave tasks one at a time, defer on overlap ([960e237](https://github.com/shortcuts/radin/commit/960e2370c92f8b2185c734556ae111920c6ea050))
* **install:** port install.sh to radin install and radin update ([0e56f28](https://github.com/shortcuts/radin/commit/0e56f28b3e079d38628b47f763ebf39f91a99deb))
* **lints:** port prose and shipped-list lints to Rust tests ([828cca4](https://github.com/shortcuts/radin/commit/828cca4c36716f1ac774514158dc10cec85e6e54))
* **record:** read the backlog to record relations and dependencies ([82e0dcb](https://github.com/shortcuts/radin/commit/82e0dcb00b55e865992169266bc5d713a4142a52))
* **record:** size entries to be worth a leaf and join items to unplanned entries ([6a5c28e](https://github.com/shortcuts/radin/commit/6a5c28eb82f235096a41be9f85b060708a8ba01f))
* **rust:** port cbm hooks, wire, repair, allow rules; delete bash and C helper ([ab3b7dc](https://github.com/shortcuts/radin/commit/ab3b7dc09304dc91a06824bb207c784e67e508a5))
* **rust:** port core layers, host, render, manifest, namespace, json edit ([9e13865](https://github.com/shortcuts/radin/commit/9e1386521493545d2a45ed8d2417778d3921e3a3))
* **rust:** port doctor, uninstall, migrate; delete bash and bats ([4ac593a](https://github.com/shortcuts/radin/commit/4ac593a7f471347aae5e452489e6855f07ba08a3))
* **rust:** port radin state to src/state, delete bash script ([fcde923](https://github.com/shortcuts/radin/commit/fcde923dd47b6fa829fb513a32e1dadd3994fdea))
* scaffold rust crate, cargo wrappers, cargo-dist and release-please ([0622acb](https://github.com/shortcuts/radin/commit/0622acb5429bad76f944d08727c66e7b8fb93c5b))
* **state:** add base-failing to record a base's red tests per task ([858b8ae](https://github.com/shortcuts/radin/commit/858b8ae2de272e00c10eaeff97a16db0e7f8bdef))
* **state:** exclusive flag keeps a time-measured task in a wave of its own ([77cf0e5](https://github.com/shortcuts/radin/commit/77cf0e5484532baa04164c9dfcc3d95d58a78e35))
* **state:** journal planned, landing marker transitions and follow-up origin ([bed7afb](https://github.com/shortcuts/radin/commit/bed7afbfa25a9003103922217ae9be6f20f78040))
* **state:** require a checks clause on SUCCESS and PLANNED ([ec27702](https://github.com/shortcuts/radin/commit/ec277025a85ede3f0f691504c36f345216bc3863))
* **state:** stamp run id, dispatch and transition context on journal, completed.json and telemetry ([c1dd4b4](https://github.com/shortcuts/radin/commit/c1dd4b4e16a5fa2f3a7303dc0ca8af734787dd5d))
* **state:** store block reason in a field, persist BLOCKED reports, rename deferred to excluded ([136b73c](https://github.com/shortcuts/radin/commit/136b73c49a529d002795d810dc56fd7e741b4120))
* **tui:** port the TUI to ratatui, delete the C source ([abf54dd](https://github.com/shortcuts/radin/commit/abf54dd0115fcf7e2684be3999f0c52786667d86))


### Bug Fixes

* **batch:** resolve contradictions in router and leaf prompts ([e055aab](https://github.com/shortcuts/radin/commit/e055aab6473249aa07a174b9f4bd26f40ab4f1b0))
* **cli:** skip a socket stdin instead of blocking on it ([ce5948b](https://github.com/shortcuts/radin/commit/ce5948b167f4cddaae6795f7fd53bebd702a8563))
* concurrency ([c83ffc9](https://github.com/shortcuts/radin/commit/c83ffc9f054e8153df84a4266a66a6a45aaf2870))
* **main:** read stdin only for the state verbs that consume it ([62be62a](https://github.com/shortcuts/radin/commit/62be62a81502a932b021c7594b79c53b59c23b8b))
* **prompt:** print agent names within 64 chars ([187d551](https://github.com/shortcuts/radin/commit/187d551245e471b0ba7929ad7c6f12705747ca8f))
* **prompt:** run every execution task on the execution model ([843e1d5](https://github.com/shortcuts/radin/commit/843e1d51f86cfae1f1a8ce4ea44cdc2856b38301))
* **prompt:** run every leaf check in the foreground ([378ddc5](https://github.com/shortcuts/radin/commit/378ddc58667b0958bd1461af883fe9a64dd60e13))
* **release:** dispatch release.yml on the release-please tag and document cargo install ([44faeb8](https://github.com/shortcuts/radin/commit/44faeb816ac4c666888d0998292bdcbb055e6708))
* **review:** judge diff scope creep by outcome, not plan file list ([1f4499b](https://github.com/shortcuts/radin/commit/1f4499ba59a177def6d688a81072688951983e4e))
* **run:** ask before deleting a stale worktree path ([a9ed4e7](https://github.com/shortcuts/radin/commit/a9ed4e78e8684b73ba8ffb88a0e9405e2d4bf68e))
* **state:** accept a SUCCESS commit with files outside the plan ([52aa346](https://github.com/shortcuts/radin/commit/52aa3464ca88600a6d1a7102d8996488ac8f86a5))
* **state:** classify a STATUS line by the word after STATUS: ([7894c1d](https://github.com/shortcuts/radin/commit/7894c1d7186fd9c67b21481440f8f9de9a0810c1))
* **state:** delete the plan file that plan-discard drops ([a0aeec9](https://github.com/shortcuts/radin/commit/a0aeec979529b2343c82b5c19f2fa69626057dd6))
* **state:** give every solo task a worktree when worktree is yes ([e103f50](https://github.com/shortcuts/radin/commit/e103f5052db02782c4ab878086071ac535c35430))
* **state:** refuse --next in wave mode ([07d2e1a](https://github.com/shortcuts/radin/commit/07d2e1abaf24f4525a240e4c5ee821c9d1e4eddd))
* **state:** refuse a non-worktree directory at the task path ([ce79854](https://github.com/shortcuts/radin/commit/ce79854d7ea3481b2061d678f491ed2da3548b96))
* **state:** reject a flag as a task id ([2515d21](https://github.com/shortcuts/radin/commit/2515d219a2d8efe310826d31b0d0a43f8be82beb))
* **state:** reject a task-report usage of all zeros ([a83f6f5](https://github.com/shortcuts/radin/commit/a83f6f50f54fb3f71b72dd0f108774bf2138397c))
* **state:** report a Finish follow-up task outside Succeeded ([c3b051a](https://github.com/shortcuts/radin/commit/c3b051a78665c8a7d25e36e03ee2d49881350f7c))
* **state:** route leftover files to the task whose plan names them ([f239d69](https://github.com/shortcuts/radin/commit/f239d693d459345a89c2be9f70816b21053e8eb0))
* **state:** skip an idle task worktree with uncommitted work when routing leftovers ([369ac44](https://github.com/shortcuts/radin/commit/369ac444289fa1270c43cecdf2b43264d2f56b19))
* **state:** stack an existing dependent branch on its dependency tip ([165d2ee](https://github.com/shortcuts/radin/commit/165d2ee3c7a11ae8b2fae6b464f86f34b5dba6fd))
* **state:** task-report prints the failure reason and refuses a different second report ([6fe86f1](https://github.com/shortcuts/radin/commit/6fe86f1799ba77322b1d8b2ee14f021cf3cf7172))
* **state:** task-report records a new failure once the debug prompt was dispatched ([9de6a00](https://github.com/shortcuts/radin/commit/9de6a0016135dc05e52d0fbadc43319b1115a75a))


### Performance Improvements

* **batch:** cut router context in phase 0 and phase 2 ([d014e01](https://github.com/shortcuts/radin/commit/d014e01fc0d138c1f3548ab122b1fa1dabe75af8))
* **test:** cut process spawns and live installs ([aaa7f11](https://github.com/shortcuts/radin/commit/aaa7f114c8504b38227479387115165c9e5597c9))

## [3.1.0](https://github.com/shortcuts/radin/compare/v3.0.0...v3.1.0) (2026-11-06)


### Features

* add argument hints ([8dd86a3](https://github.com/shortcuts/radin/commit/8dd86a3579c97d1de3057cd235d80f66c0d59353))
* **batch:** run Phase 4 in waves under a cap when worktree is yes ([13c3d83](https://github.com/shortcuts/radin/commit/13c3d8358bed6992258d9ce620f2c495c0174b7f))
* **state:** add plan-discard verb for wave tasks ([0527d8b](https://github.com/shortcuts/radin/commit/0527d8b07a6d93485e039f8c028c305eb7eff395))
* **state:** add wave verb for the ready set ([0d5b336](https://github.com/shortcuts/radin/commit/0d5b336625aedecc3f8225620da02e0b4f95a907))
* **state:** add wave-partition verb ([2cc99b5](https://github.com/shortcuts/radin/commit/2cc99b5c5203010c8c8ff6036d6e843522120561))
* **state:** fail task-report when the commit leaves its plan paths ([821f1d7](https://github.com/shortcuts/radin/commit/821f1d73bfecb06289f77920bf17b458e79ee695))
* **state:** worktree only for a group of two or more tasks ([711de8c](https://github.com/shortcuts/radin/commit/711de8c2dbe9e36f0becc847db15502d64ae626e))
* **telemetry:** add radin telemetry record and report-error ([abd3bac](https://github.com/shortcuts/radin/commit/abd3bacc065bdf4ce7937963841810fe72921d37))


### Bug Fixes

* ci ([860c25a](https://github.com/shortcuts/radin/commit/860c25a3585c650908198f281787a176437b8308))
* delete after migration ([8dc61fc](https://github.com/shortcuts/radin/commit/8dc61fcd07a264f07484480227fd51f7e3c20aec))
* **host:** route agents CLI calls to .agents/.radin ([7ad010f](https://github.com/shortcuts/radin/commit/7ad010f4ad604955a7eec60ae8b77d7ab19a0503))
* **prompt:** read templates from hosts/&lt;host&gt;/lib ([fa77819](https://github.com/shortcuts/radin/commit/fa778199f1ffa1c3aed8ab715679ac4f68535895))

## [3.0.0](https://github.com/shortcuts/radin/compare/v2.2.0...v3.0.0) (2026-11-04)


### ⚠ BREAKING CHANGES

* move ~/.claude/.radin to ~/.radin on install
* move radin home to ~/.radin with rendered md under hosts/claude/lib

### Features

* agents variant of leaf contract, explore rule and review dispatch ([277195b](https://github.com/shortcuts/radin/commit/277195bd995f85a6e2b1d351a8f2f43d27bf1610))
* agents variant of the run loop in radin-run.md ([b638b63](https://github.com/shortcuts/radin/commit/b638b63c67b34cf5ce6d438f5a6888aa3f6ce570))
* **backlog:** merge claude and agents backlogs read-only in the CLI and TUI ([2fdaccf](https://github.com/shortcuts/radin/commit/2fdaccf5d3a637f81e1072d24523b8c10660a218))
* **doctor:** check every installed host from the manifest ([7b1ab34](https://github.com/shortcuts/radin/commit/7b1ab34623ae9c9b1dddd0dada5ed3be3be2d08e))
* global --host flag selects per-host state directory ([2f257dc](https://github.com/shortcuts/radin/commit/2f257dc85d31db7803ddd7648c7317bb10fb681d))
* host render engine with marker blocks and forbid lists ([35d307e](https://github.com/shortcuts/radin/commit/35d307ef416bb934b9cfdd44d73db9c1ffe12f24))
* host-neutral ask wording in the agents render ([b673058](https://github.com/shortcuts/radin/commit/b6730581ad2ba0bf13e03440edd73e5f868c0713))
* install.sh host selection, flags and manifest v2 ([2b2e5c1](https://github.com/shortcuts/radin/commit/2b2e5c13367fc2138b430f1d29b99f5f1be9ce57))
* **install:** ask every question in one stepper wizard ([29fbb9f](https://github.com/shortcuts/radin/commit/29fbb9f9786a35c7a6c5320b817cef32459f350c))
* **install:** fetch companion skills for the agents host ([09e3fdf](https://github.com/shortcuts/radin/commit/09e3fdf9d1aa6ce723095b638a1e67c3de5a704f))
* **install:** render per host, preflight targets, track digests ([1e50f2d](https://github.com/shortcuts/radin/commit/1e50f2d7930238521d3f5e7bee605e544370c393))
* **install:** run Codex companion steps and write AGENTS.md guidance ([b063752](https://github.com/shortcuts/radin/commit/b0637528eee66ee827270cbdc3f457d169102ab8))
* **install:** write opencode agents, guidance and allow rule, run opencode companions ([fa3aea1](https://github.com/shortcuts/radin/commit/fa3aea12815bdc5219a423fe194f79c551fc03d6))
* move ~/.claude/.radin to ~/.radin on install ([a862f46](https://github.com/shortcuts/radin/commit/a862f46a57584b2626ae065aa5cc8807655c0e4f))
* move radin home to ~/.radin with rendered md under hosts/claude/lib ([bf87e95](https://github.com/shortcuts/radin/commit/bf87e95e0b9ce8c9944e6129a1aadfb93e91b5b9))
* per-host skill-name tables for companion skills ([616b04a](https://github.com/shortcuts/radin/commit/616b04ab1efef950e96e968975128b6dda5261f6))
* **prompt:** drop model and effort lines on agents host ([c784864](https://github.com/shortcuts/radin/commit/c784864115372dbd1c6d03a2c0c79c660ec83c77))
* **radin-record:** pick decision channel by clarity and complexity ([e8c8f2d](https://github.com/shortcuts/radin/commit/e8c8f2d833f72ccca178b19403f56352b7589cff))
* **state:** stack a task on its unmerged dependency's branch ([9c34410](https://github.com/shortcuts/radin/commit/9c3441031418cac2a46f25e06e0a6d462c62aa7a))
* **uninstall:** remove every host's radin files in one global run ([73e603f](https://github.com/shortcuts/radin/commit/73e603f9fff52e1b2c741aff0b554c00192cba0a))
* **update:** keep a failed host in the manifest and ask nothing ([ffbd8fe](https://github.com/shortcuts/radin/commit/ffbd8fe1a73752ae96bb6315dbbd2088a34f004b))
* **verify-hosts:** drive real opencode and codex CLIs without a model call ([123febe](https://github.com/shortcuts/radin/commit/123febe8c91345228777d9e82f41221a8c662456))


### Bug Fixes

* **lint:** fail forbid lint on a bad host marker ([410d7d7](https://github.com/shortcuts/radin/commit/410d7d7e7ed605a9fe4595e1cb78e6e1bfb51e7b))
* **recovery:** drop model and effort tokens from the agents render ([6ad4eb7](https://github.com/shortcuts/radin/commit/6ad4eb781fc4816cdaddadcaf946947f5328dac9))
* **report:** say the session gate reviewed only when it ran ([c400264](https://github.com/shortcuts/radin/commit/c400264c68748e480a80e39f55b10a288e717036))


### Performance Improvements

* **install:** skip present companions, one line per step, shard install tests ([8fe2c92](https://github.com/shortcuts/radin/commit/8fe2c92a3d50852c9ffbdd57edbe21e8c60b108d))

## [2.2.0](https://github.com/shortcuts/radin/compare/v2.1.0...v2.2.0) (2026-11-03)


### Features

* **install:** allow Read of ~/.claude/.radin in settings.json ([aa27855](https://github.com/shortcuts/radin/commit/aa278553fb16b88e6af48dfddbe800cbbcc9988b))
* teardown ([e13fecd](https://github.com/shortcuts/radin/commit/e13fecd221690731584b904c9b32e49a270d65b7))


### Bug Fixes

* backlog trimming ([e941b9c](https://github.com/shortcuts/radin/commit/e941b9c2c0bf927b8e559730225922950e20d787))
* better worktree support ([d4f7e5e](https://github.com/shortcuts/radin/commit/d4f7e5ebd337cd33d905e2d6f7b358eeede31369))
* commit dirty trees instead of stashing or skipping ([bdca693](https://github.com/shortcuts/radin/commit/bdca69375ab7d10925ffc5046243b10c214c2529))
* leaf fixes a red base or files a fix entry ([4929709](https://github.com/shortcuts/radin/commit/4929709b8cd6940765ac0e13febb1c3a17b238a4))
* lint on release ([cfe4e96](https://github.com/shortcuts/radin/commit/cfe4e965f331ef792133526aa2d886444cc02165))
* merge before report ([d5ea741](https://github.com/shortcuts/radin/commit/d5ea74112663bba7b5e1fc8c819b908ee3d2bef2))
* prevent stalled agents ([903301a](https://github.com/shortcuts/radin/commit/903301accd9817d7e38c734daa731be812f66cef))
* **prompt:** keep radin state out of the base stash ([cfb14ae](https://github.com/shortcuts/radin/commit/cfb14aed7c682389b778eb6445d7cc27c2262a81))
* review and plan size truncated ([db50ea4](https://github.com/shortcuts/radin/commit/db50ea4ef89827e4c898a4b87b8ed16251155378))
* stalled leaf contract ([48acfa7](https://github.com/shortcuts/radin/commit/48acfa70f1eedf1f759f0855f2b50a38161623d1))

## [2.1.0](https://github.com/shortcuts/radin/compare/v2.0.0...v2.1.0) (2026-10-29)


### Features

* backlog fact verb validates the fact label ([7296505](https://github.com/shortcuts/radin/commit/7296505fb88a8bac40f78124cdd9a13aae09df66))
* **backlog:** resolve titles in set-deps and add --deps ([22c22dc](https://github.com/shortcuts/radin/commit/22c22dc5016f1ed57ec7c5192423880d24abb1c3))
* **batch:** refine selected tasks before execution ([e84a0c1](https://github.com/shortcuts/radin/commit/e84a0c1de2376ba118fafbccb6b85bac3a9d5d50))
* **check-prose:** flag raw git in router prose ([bfeb02e](https://github.com/shortcuts/radin/commit/bfeb02efbc5bc4b193a9def5a5394595f1bbf6a1))
* **cli:** accept --help on backlog and state, document manual task-done ([7161786](https://github.com/shortcuts/radin/commit/71617864d12cb5bee63c60e1adcdf43eeac71838))
* **doctor:** fail on a settings.json hook command that does not resolve ([8ad6625](https://github.com/shortcuts/radin/commit/8ad6625d204b496de0bbe19fc62130c7130c93a3))
* favor epic grouping with context ([a9c8a6d](https://github.com/shortcuts/radin/commit/a9c8a6d70820e006487d60f42e1bfb8264c32b51))
* **install:** add RADIN_EFFORT_&lt;ROLE&gt; tokens and effort line in radin prompt ([b6e4ab9](https://github.com/shortcuts/radin/commit/b6e4ab94bfb29caa6e8f89995a5942f71a9ea166))
* **merge:** merge session branches at Phase 5.5 without asking ([e378170](https://github.com/shortcuts/radin/commit/e378170d062c684534102ad2fac904dc0d5e28cb))
* **merge:** squash task branches at merge so no wip commit reaches base ([8e20181](https://github.com/shortcuts/radin/commit/8e20181b8a170dd1aeda26367621c743340d00ce))
* order --only accepts order numbers and titles ([4544a38](https://github.com/shortcuts/radin/commit/4544a38aa07276108b36b503d01a71a93741eab9))
* **record:** append entries without a batch approval gate ([98e0cbc](https://github.com/shortcuts/radin/commit/98e0cbcd6c51c732d054f56783277813179c1c7a))
* **review:** rate scope risk and end each reply with blind spots ([ab2136a](https://github.com/shortcuts/radin/commit/ab2136afeb29c2a8221421e0939330390faf65db))
* **run:** offer to settle waiting decisions at the end of a run ([d602c7a](https://github.com/shortcuts/radin/commit/d602c7a5735a9c3898acc07a38fd8ec06b46d9f7))
* **scope:** add plan-covers column to --attribute ([e505642](https://github.com/shortcuts/radin/commit/e505642b7815af1449ac7355ba8ffc91aa7f23fc))
* **scope:** print plan and facts columns in scope --specs ([f38609c](https://github.com/shortcuts/radin/commit/f38609c2756707dc9216df428dc1207305a8f8c2))
* **state:** add leftovers verb listing unmerged radin branches, stashes and foreign worktrees ([695a992](https://github.com/shortcuts/radin/commit/695a992f0a2990337ccf01a7bf57d725ccd84eb5))
* **state:** add merge verb for clean task-branch merges ([5ed5d78](https://github.com/shortcuts/radin/commit/5ed5d78638c29b95ec325ab8a4eda3ccde2add93))
* **state:** add preflight verb for run-loop startup ([048a93c](https://github.com/shortcuts/radin/commit/048a93c93164ee236cef35498bba0c742345aaf0))
* **state:** add resume verb for failed and blocked triage ([026deee](https://github.com/shortcuts/radin/commit/026deeec50e8f78e8aed446d3f271c019c1720fd))
* **state:** count a task done only when its commit is in the base branch ([31ef0e3](https://github.com/shortcuts/radin/commit/31ef0e3f7079f98a7847b9d6af1895bae7142ce1))
* **state:** reconcile finished leftover branches at batch start ([93b9158](https://github.com/shortcuts/radin/commit/93b9158b07028d19dd66983445e3fa5153b8f3f6))
* **state:** render branch, tip, worktree and bisect map into gate prompt ([246ab4f](https://github.com/shortcuts/radin/commit/246ab4fcbfec031576759c71fd9cfd88f8a0e575))
* **state:** triage radin-batch stashes and apply a claimed one as the task's base ([4590d80](https://github.com/shortcuts/radin/commit/4590d80b49b49619ac21d82d6e5f5a58de1c1d74))
* **stats:** attribute sub-agent tokens to roles and tasks from transcripts ([e9a6e78](https://github.com/shortcuts/radin/commit/e9a6e78c6cb8c6a80176dbd5bc7e7a2655c5677c))
* **stats:** show tokens per task and per tool call beside failed, debug and clean% ([4903f26](https://github.com/shortcuts/radin/commit/4903f26f6c0761f8025739ab402ea2a7930155e9))
* task-report records the planning leaf's PLANNED sizing ([cdaacda](https://github.com/shortcuts/radin/commit/cdaacda0285bd8c1c1781f381d45b5ce87d882aa))


### Bug Fixes

* **batch/do:** review at the end ([e82ca12](https://github.com/shortcuts/radin/commit/e82ca12dbf46e4443cb3468fcafe3e2b273298d8))
* commit stalled task work as wip and move on ([168dff5](https://github.com/shortcuts/radin/commit/168dff54358f9c20b8e8f2322092754c19eb7669))
* install of ponytail ([7f2257c](https://github.com/shortcuts/radin/commit/7f2257c95d0268a93a8b8f31740c0b094006ba53))
* install raises codebase-memory hook timeouts to 10 s ([f9372a5](https://github.com/shortcuts/radin/commit/f9372a55bef27341e7f9c578c9762b516624249a))
* **install:** correct run-loop facts in guidance and rank rule ([5f03641](https://github.com/shortcuts/radin/commit/5f0364193043390c2cb2780a691b9b224fe0e4f5))
* **install:** fetch main when piped, not latest release ([bdd9bcc](https://github.com/shortcuts/radin/commit/bdd9bcc6c2f02a116c6a07311628b737a1b68975))
* leaf runs the full suite only when its task needs it ([be8fe11](https://github.com/shortcuts/radin/commit/be8fe11e842be2f1ca429c50c55f5d25d65041ac))
* **make:** run install.bats serially, GNU parallel is not a dependency ([b7451c7](https://github.com/shortcuts/radin/commit/b7451c7b883173202c5f024ba7b3a0f65a3bb292))
* pick the execution model by complexity, not category ([1988980](https://github.com/shortcuts/radin/commit/1988980fe829c0f51765dd70275ce348c8e002d6))
* prevent stalled agents ([cc3fc63](https://github.com/shortcuts/radin/commit/cc3fc63587ce434f9a29124ccd063f89ecbfeabd))
* prompt script creates state/facts, drop leaf mkdir sentences ([59881d2](https://github.com/shortcuts/radin/commit/59881d21c076aab3c5d383106034b5561b39e78e))
* record askuserquestion ([13655bd](https://github.com/shortcuts/radin/commit/13655bde32f3c357a4e5d8c5ed17dbf2d243a585))
* retry attempt ([a0de400](https://github.com/shortcuts/radin/commit/a0de4006ef4b8605894674bd1163c5a9b8cf5c30))
* review ([655a40f](https://github.com/shortcuts/radin/commit/655a40fd8070a7ed02d59b825e14e33a28323e7f))
* review ([39d4790](https://github.com/shortcuts/radin/commit/39d479084e819498d16ea5e5d7472e1ea3692b84))
* review resolve backlog items ([fc775f5](https://github.com/shortcuts/radin/commit/fc775f59bbeb125496154a4611c31ea67990f347))
* **review:** add findings to thread ([94abe9a](https://github.com/shortcuts/radin/commit/94abe9a5ddb7d8c1248d3223690b732fc4307c03))
* **review:** find back backlog items on review ([eb14dc2](https://github.com/shortcuts/radin/commit/eb14dc2dbdb5c874e73e151635efaca915b4ec87))
* **review:** properly surface findings ([eef96af](https://github.com/shortcuts/radin/commit/eef96af86971bc5ee173b8f8f7cf774ade2d2be4))
* **review:** show triage list in the gate dialog ([f9f9a53](https://github.com/shortcuts/radin/commit/f9f9a538996ea209bdc117e0cff0375337fdbd94))
* scope retrieval ([2f99797](https://github.com/shortcuts/radin/commit/2f99797eb52dd60662f2847dda8229b79a010209))
* size tasks at record and plan time, not in a dispatch of their own ([cb58d81](https://github.com/shortcuts/radin/commit/cb58d81b1af38b694cc8f8b82581e4f8aedb0524))
* size unflagged radin-review entries at add time ([681eb35](https://github.com/shortcuts/radin/commit/681eb35e76109cb26d98d9314e05ee5317a3f10f))
* **state:** journal the stash commit hash, not stash@{0} ([444d643](https://github.com/shortcuts/radin/commit/444d643cfa2cbfdaac70e2dae18a063a0103fe4c))
* **state:** land every task branch, finished or not ([9b5d577](https://github.com/shortcuts/radin/commit/9b5d577fa28ff2e9746c1aaf0b057a0686bae50a))
* **test:** exclude effort tokens from mid-run install check ([1784d78](https://github.com/shortcuts/radin/commit/1784d785799e27caa3b456052097f1f6f25dd7f4))
* **test:** unset CLAUDE_CONFIG_DIR in cbm-config setup ([830625a](https://github.com/shortcuts/radin/commit/830625aaf16cc02c759cdff08dd16b278ea32032))

## [2.0.0](https://github.com/shortcuts/radin/compare/v1.0.1...v2.0.0) (2026-10-19)

### ⚠ BREAKING CHANGES

* **install:** `install.sh --force` and `make install-force` are gone; a plain install upgrades every companion. `radin update` runs no companion installer and asks the model question again.
* **state:** one CLI call per task, namespace from cwd
* **state:** `task-done` and `triage` read the recorded branch instead of deriving `radin/<id>`, so a task prepared by an older session reports an unknown branch. Nothing backfills the four new fields.
* **backlog:** an existing backlog is not migrated. Re-state each task's criteria, plan pointers and skills with `set-meta`/`add-plan`, then delete those labels from the body.
* **backlog:** own the execution order in the CLI
* **state:** steps entries carry a debugged flag and a fifth `deferred` status, steps-init takes a fourth stdin field, completed.json carries a title, task-done exits 3 on a hash that is not reachable from the task's branch, and lib/radin-execute-dirty.md is deleted -- it was one CLI call.
* **tui:** enter no longer opens $EDITOR on a task row -- e does, and always did.
* **tui:** the row is no longer coloured; the priority cell is.
* **tui:** `n` no longer creates a task; `a` does. `/` no longer hides non-matching rows -- every row stays visible and a `*` in the left margin marks a match.

### Features

* add no comment rule ([1cc540c](https://github.com/shortcuts/radin/commit/1cc540cb3923edefa15658604e23c4e9151936b8))
* **backlog:** add files verb printing plan Changes paths ([7d200a1](https://github.com/shortcuts/radin/commit/7d200a132508441d5a83e4db496a190032d9ed5d))
* **backlog:** add scope verb, order --only/--first ([bf6f2d3](https://github.com/shortcuts/radin/commit/bf6f2d36414d7d99a01c5daf9b7871c489e903a2))
* **backlog:** add takes meta flags, prints bare id ([c92e4b9](https://github.com/shortcuts/radin/commit/c92e4b9afeaa4d83d7c299285230e75580dc82ea))
* **backlog:** group tasks under epic directories ([6daf023](https://github.com/shortcuts/radin/commit/6daf0238a0885125f3f2c396670db70b5bfa8c96))
* **backlog:** own the execution order in the CLI ([8e78461](https://github.com/shortcuts/radin/commit/8e78461338d06597061d74b704aceaa71c132141))
* **backlog:** parse an **Acceptance:** checklist out of a task body ([26c66a8](https://github.com/shortcuts/radin/commit/26c66a8e84b9ea0ffb18c3fc7abeb9e3034a4534))
* **backlog:** restrict priority to a Fibonacci scale ([f99168b](https://github.com/shortcuts/radin/commit/f99168b09c4b20d238336400ae51d2085c740712))
* **backlog:** store priority and depends_on on the index line ([0615572](https://github.com/shortcuts/radin/commit/0615572350bd557e0ad39f23f12df6f645ec50e9))
* **cli:** add radin stats, retire radin-show, radin-doctor, radin-setup-hooks ([0cd2d08](https://github.com/shortcuts/radin/commit/0cd2d084ceb2753d76964d7c9bec21d4ab4cca5c))
* **cli:** add scope --commits, wire, plan-target slugs ([b5aef4f](https://github.com/shortcuts/radin/commit/b5aef4f50dcc1b30f638e08baf929539c79e8060))
* **cli:** open the TUI on bare radin, add radin help ([a6036ca](https://github.com/shortcuts/radin/commit/a6036cabbaed79a9a852f5c835956866c968aec9))
* decide at record time whether a task needs a plan ([55c3bae](https://github.com/shortcuts/radin/commit/55c3bae3615ed423cf4d3da347d9854d886e41df))
* **execute:** add STATUS: INCONCLUSIVE verdict for unverifiable changes ([e887e69](https://github.com/shortcuts/radin/commit/e887e69dd2a3d109e611326ddbf339f9e474b838))
* **execute:** ask per session whether the full suite runs per task or at the end ([7fbf2ee](https://github.com/shortcuts/radin/commit/7fbf2ee0043f8480bccf1b74b83f4f6d01589b00))
* **execute:** ask the user on failed or blocked tasks and re-run, never defer ([9ea3575](https://github.com/shortcuts/radin/commit/9ea35755f314f17d0576a6a0f418ccc17300d300))
* **execute:** drop test mode, leaf verifies its own work ([b387b13](https://github.com/shortcuts/radin/commit/b387b13ee54b331ab9fdcb53c2016a0692dcd0d2))
* **execute:** review the staged diff before each task commits ([d78dbb2](https://github.com/shortcuts/radin/commit/d78dbb276b1351ea185e0ac38f66ad31d509fe61))
* **execute:** run full suite once per session on a shared branch ([5daa859](https://github.com/shortcuts/radin/commit/5daa8594c4585cb6ca02b8621f323c25c6fbd928))
* **install:** fetch unslop and technical-writing from cursor/plugins main ([ef7fbd2](https://github.com/shortcuts/radin/commit/ef7fbd26b969747e7e9ce4a6861ea8031c11578a))
* **install:** run chore tasks on their own model role ([cbf4c22](https://github.com/shortcuts/radin/commit/cbf4c2289cf5f23ce0503a602b0f58b77f65209d))
* **install:** split install and update paths ([6563635](https://github.com/shortcuts/radin/commit/6563635f902501376a81d106bd35a35c4c165b2a))
* make record read from atlassian ([b89d8c2](https://github.com/shortcuts/radin/commit/b89d8c2a4d448dc7bb938e1579f32f02f8909fa3))
* one review core for plan, diff and session; evidence-checked plans ([5ee7c80](https://github.com/shortcuts/radin/commit/5ee7c80deb11337ee7fc1ed79a8e72204d917aa3))
* **plan:** add Modes and states section to plan template ([7d9c975](https://github.com/shortcuts/radin/commit/7d9c975f882c12145e2ec68ff57340c5886df30e))
* **plan:** add Reach and reuse section to plan template ([103a335](https://github.com/shortcuts/radin/commit/103a3354c6837ab1e615b0bb8f47db08d28dd725))
* **plan:** add Rubrics triggered section to plan template ([e604d5a](https://github.com/shortcuts/radin/commit/e604d5a9dc06085d2fbcba96c7c2b54bf0ab0620))
* **prioritization:** obey human-set priority and depends_on ([bb20265](https://github.com/shortcuts/radin/commit/bb202652e1959946bb4f47324126ee195bb9b8ca))
* **prompt:** demand test evidence, plan-deviation rule, reuse ponytail hook ([6b16657](https://github.com/shortcuts/radin/commit/6b16657216ddd33c31d516830639094706940116))
* **prompt:** leaf sub-agents end with only the STATUS: line ([07ff1d8](https://github.com/shortcuts/radin/commit/07ff1d83be4643fbd3e3075d29430679029ba7aa))
* **prompt:** name sibling sites in diagnoses, cap leaf reports ([82726e1](https://github.com/shortcuts/radin/commit/82726e1b4180eadb4cb605c51bbe4c4481c55db3))
* **prompt:** warn execution prompts when a plan's files changed since add-plan ([2e372e9](https://github.com/shortcuts/radin/commit/2e372e9e938828641ea99d2d896f14223f9330ca))
* properly leverage cbm tools ([681bb1b](https://github.com/shortcuts/radin/commit/681bb1b5130d2fbde34293ddee5ae6489490441d))
* **radin-execute:** plan every confirmed task in one wave ([67880fc](https://github.com/shortcuts/radin/commit/67880fcfe888ffc85f299204d57f36de3f44ae97))
* report what each task built, chose and left open ([96ff7ef](https://github.com/shortcuts/radin/commit/96ff7efe9df5f211ed4b343b9ab4aa07b516ffea))
* **review:** severity, evidence rung and caller trace per finding ([f2b846d](https://github.com/shortcuts/radin/commit/f2b846d39bfa6add6c06805e2092042ce38a33db))
* **review:** sort triage into Act on, Consider, Noted, Dismissed ([c9b83fd](https://github.com/shortcuts/radin/commit/c9b83fd7cf8944a48b1cd91f6d9dff40808d71bb))
* **review:** surface recurring plan-template sections in Step 6 ([bcba464](https://github.com/shortcuts/radin/commit/bcba4640bc521d2fe48760c68a1d901db235729f))
* **review:** tag findings with origin, journal them, roll up in report ([f63e6c9](https://github.com/shortcuts/radin/commit/f63e6c9639c7ebec653cbc3d7ba76d8c23e08679))
* **run:** add /radin-run skill, record one prompt then execute that task ([656b788](https://github.com/shortcuts/radin/commit/656b788bd9a69b3d51e01112d68cdfe3dea61ffd))
* **run:** scope execute and implement to a named epic or task ([a14fd98](https://github.com/shortcuts/radin/commit/a14fd98559a76fb257b5c0d64e99563c104fad6e))
* **scope:** add --attribute mapping cited lines to task and plan ([7192118](https://github.com/shortcuts/radin/commit/7192118d668a5522850090d1df37ac6f9334abf0))
* **scope:** add --tasks, the completed ids a scope covers ([bf92aae](https://github.com/shortcuts/radin/commit/bf92aae2e3bc74e19ce663d0c04c91175e971866))
* **scope:** add role column to --specs and --bucket filter ([01c03c4](https://github.com/shortcuts/radin/commit/01c03c44ab687e278fef36f66b9e3c3a63530d2a))
* **skills:** add radin-implement, radin-execute without the planning pass ([ceebc4f](https://github.com/shortcuts/radin/commit/ceebc4fb426eee81e0a45eb0c0fc988a6e3879a9))
* **skills:** end every skill with a Reply line, label Fact and Root cause lines ([12befae](https://github.com/shortcuts/radin/commit/12befaeb1881f15c12fb163e81e504ec04c9de42))
* **skills:** grill the user instead of assuming on a broad task ([76c8f5b](https://github.com/shortcuts/radin/commit/76c8f5b65461de640c8f6b401f330ed28d118066))
* **state:** add session-commits and gate-fix verbs ([1ad8b86](https://github.com/shortcuts/radin/commit/1ad8b861bd0f1a9b9373831187443d5de28c658a))
* **state:** add steps-list for resume triage ([aba9bba](https://github.com/shortcuts/radin/commit/aba9bbad45058e92bd6fadb8df4c478a523010c4))
* **state:** add task-fact, parse STATUS lines in task-diagnosis ([a41a101](https://github.com/shortcuts/radin/commit/a41a10163982d177174af0f7321d4f59dca182f7))
* **state:** add trace, the provenance lookup in all directions ([69aacf9](https://github.com/shortcuts/radin/commit/69aacf992dcea876351456ded25a51e4633adaf3))
* **state:** halt after three failures in a row, retry infra deaths ([d148afb](https://github.com/shortcuts/radin/commit/d148afb635924a1662b4c453fd9be3ce0e0b336f))
* **state:** name plan sections that recur across review findings ([d21140a](https://github.com/shortcuts/radin/commit/d21140a3ac3f28dd12ab87df3ac39c2f13a68212))
* **state:** one CLI call per task, namespace from cwd ([507463a](https://github.com/shortcuts/radin/commit/507463a976f36f7908ea81c83f37bbed3f8364be))
* **state:** own radin-execute's loop in the CLI ([e8b65fa](https://github.com/shortcuts/radin/commit/e8b65fa9f7207dc334eb0f2798ecae6d3ce26e86))
* **state:** record execution provenance on the completed line ([bc0ff8c](https://github.com/shortcuts/radin/commit/bc0ff8cc1829fd9fe1b383ee09a57a2ad8cb5b6f))
* **state:** report out-of-plan files a task's commit changed ([9c4fcba](https://github.com/shortcuts/radin/commit/9c4fcba4429690c83bbace2b5eda736e5194e151))
* **state:** task-next prints overlap hint for execution tasks ([168923c](https://github.com/shortcuts/radin/commit/168923c3ef4bcb16eaec513c59d45c869f607acb))
* **state:** task-report --next claims next task on continue ([bbfc670](https://github.com/shortcuts/radin/commit/bbfc670d4ee23c1de2805fb15b0c59b8bfbc6559))
* **state:** task-report --usage journals sub-agent usage, report sums per kind ([f1a3a65](https://github.com/shortcuts/radin/commit/f1a3a6525db902a3949bd6688d2d0ee47be33d58))
* **state:** task-report journals unproven acceptance criteria ([149843d](https://github.com/shortcuts/radin/commit/149843d7056974e79fd47ffac18f772117f2eced))
* **stats:** count sub-agent transcripts, add rtk gain and caveman-stats ([fa6106d](https://github.com/shortcuts/radin/commit/fa6106d604744b91eb780d4a99ac7e3f2ef46030))
* **tui:** / is a search, n/N walk matches, a creates ([0bcb617](https://github.com/shortcuts/radin/commit/0bcb617f94fae38e9cf6c912f3634ccaf3b79d40))
* **tui:** 256-colour palette, boxed panes, accent selection ([1e4cd23](https://github.com/shortcuts/radin/commit/1e4cd23edbbf85391d5f177182afe5dd398a0305))
* **tui:** add `radin tui`, a human backlog browser ([2f8b51a](https://github.com/shortcuts/radin/commit/2f8b51a95f855b8a710e4c639e2da2a872bbe5c9))
* **tui:** add epic tree, detail pane and Done view ([bfe772d](https://github.com/shortcuts/radin/commit/bfe772dc48a0489cad88302ec1b92c0d49f8a72a))
* **tui:** add keys to set priority, deps and epic ([4960ab0](https://github.com/shortcuts/radin/commit/4960ab08855a94ee535f72892270c90628720d48))
* **tui:** colour rows by relative priority band ([41a51c7](https://github.com/shortcuts/radin/commit/41a51c7e1e54b4412384ad1a4a499b790a520386))
* **tui:** draw epic children as a tree with box-drawing connectors ([8ad0579](https://github.com/shortcuts/radin/commit/8ad057920ef392cad9af01463fccdd70c6920629))
* **tui:** e edit epic DESCRIPTION.md on epic row ([1193e20](https://github.com/shortcuts/radin/commit/1193e201eeb16b84a348fc4586d4806e7e904f61))
* **tui:** fence the panes, section the detail, widen colour ([c2db12c](https://github.com/shortcuts/radin/commit/c2db12c6f62128470a62ebb39df4a70013840a8b))
* **tui:** list in creation order, Shift keys to sort ([7668e1e](https://github.com/shortcuts/radin/commit/7668e1e2fb5396d231f4d32d6cab6f1e6d50468f))
* **tui:** o pages the execution order ([8a1f14d](https://github.com/shortcuts/radin/commit/8a1f14d8d4605225ea9199b2bc2ffe1ef3875342))
* **tui:** poll index.jsonl every 5s ([c6a07f7](https://github.com/shortcuts/radin/commit/c6a07f793508ca8fe022776c4cc4933aefdedb76))
* **tui:** priority is its own column, coloured absolutely ([9bd5304](https://github.com/shortcuts/radin/commit/9bd5304e6fb4d503d1f4ca9bde5d3db8911a2508))
* **tui:** split the detail into a markdown right pane ([2c927ec](https://github.com/shortcuts/radin/commit/2c927ecbd69225a7e98ed124b23a29ebff6f6d88))
* **tui:** switch the detail pane between task body and plan ([60e4f46](https://github.com/shortcuts/radin/commit/60e4f46c2ba49c7958b0ec7c66562d5c86160071))

### Bug Fixes

* backlog per worktree ([6295e5b](https://github.com/shortcuts/radin/commit/6295e5bcffdc72a025b3a4012071c68b6de48eb2))
* **backlog:** add-plan runs plan-lint, refuses a bad plan ([994e5fb](https://github.com/shortcuts/radin/commit/994e5fbf86ba32f5000ecee80ea34b76c40d55e5))
* **backlog:** reject tab and newline in titles ([d11a7bc](https://github.com/shortcuts/radin/commit/d11a7bc25f98381cf9b4f5da28a6274c79b0f5f6))
* **batch:** resume asks open blocked questions before retry ([54d29b2](https://github.com/shortcuts/radin/commit/54d29b2dbb6e684e3f002e5bda22060971c81eac))
* **cbm-config:** prune dead hooks wrapped in sh, not just a bare path ([186da83](https://github.com/shortcuts/radin/commit/186da833ce9483d89ace6bb702bc1c6b7286b233))
* **cbm-config:** rewrite cbm hook commands to the ~/ form ([f2a6b73](https://github.com/shortcuts/radin/commit/f2a6b73fbd9a3d951a075e96069c0798da978ec9))
* doctor ([3536c10](https://github.com/shortcuts/radin/commit/3536c10421caaef47ab4f09d9499140870ae7785))
* drop intermediate reviews ([a057a68](https://github.com/shortcuts/radin/commit/a057a68c8dcf7849c9fda93cfab7c7920912592e))
* install ([09ce73b](https://github.com/shortcuts/radin/commit/09ce73b0569e7ce747183464020c24535caba2d6))
* install ([019e95f](https://github.com/shortcuts/radin/commit/019e95ff038ce7f6436aad0711169881b9bf2fea))
* install order ([639a538](https://github.com/shortcuts/radin/commit/639a5384cc8f37feb4a363d2e06adbeab75ff07f))
* **install:** enable disabled plugins, make radin-show user-only ([c4f40d7](https://github.com/shortcuts/radin/commit/c4f40d740f7a2d23683bfa9a44407c343913666d))
* **install:** log the cbm-config trace instead of relaying it ([b4f7b44](https://github.com/shortcuts/radin/commit/b4f7b44362526e473cbf4376388467cff11db94b))
* **install:** remove retired skills, not only renamed ones ([011a6a2](https://github.com/shortcuts/radin/commit/011a6a2983db0f9e003629fd6991431c69d1cbf0))
* intel install ([b3004e8](https://github.com/shortcuts/radin/commit/b3004e8cc3433f9ac758c1e4c0de5a5907bd7fef))
* make codebase-memory-mcp guidance and hooks reach agents ([ddc1b69](https://github.com/shortcuts/radin/commit/ddc1b69b541b51dc82adb8c37ac8eebae6d271df))
* name ([d977f42](https://github.com/shortcuts/radin/commit/d977f42703443bb1c224a9f3c4dca74f4fba6bdf))
* radin lib path ([17d51f8](https://github.com/shortcuts/radin/commit/17d51f823a272258f88d7584552624933ba7eb8a))
* **radin-plan:** print the six fields find now returns ([980f57b](https://github.com/shortcuts/radin/commit/980f57bdf2a7b573206d45899b089500fdb4315d))
* **radin-record:** fix typo and list indentation in Step 1 ([79367bf](https://github.com/shortcuts/radin/commit/79367bff3f7d095042e8f408ae84f591f25e0b5f))
* **radin-record:** set depends_on via set-deps ([e1407d5](https://github.com/shortcuts/radin/commit/e1407d50722bd94168dddeae1e334560eca05ba7))
* **recovery:** review exit-3 commits in a sub-agent ([6c8e45f](https://github.com/shortcuts/radin/commit/6c8e45f391364f15f32cc3e061ef85f6e84ed20d))
* review surface findings ([95fdcfc](https://github.com/shortcuts/radin/commit/95fdcfc29ce9207947174f6d11b87c0225695d21))
* **review:** sort backlog entries into spec and decisions without asking ([a86d484](https://github.com/shortcuts/radin/commit/a86d4847e046a4e219d428adc3e11fcd8a76777c))
* **review:** tackle now runs radin-batch, not user-only radin-do ([65e5255](https://github.com/shortcuts/radin/commit/65e5255792b788c4773858e8c419b570bad4a310))
* **run:** pull a scoped task's dependencies into the scope ([11d5fb1](https://github.com/shortcuts/radin/commit/11d5fb1cfcaf43d959a73acba5464df9ead329c9))
* **scope:** non-dir scopes print empty passes ([efb41e6](https://github.com/shortcuts/radin/commit/efb41e666b1c844764e6d68ce2bdb4fb5a3ece6d))
* **state:** cap planning dispatches, retry a planning leaf with no STATUS ([8ecc6e0](https://github.com/shortcuts/radin/commit/8ecc6e0073b40182f5b69e0e36ead5d97c622fd2))
* **state:** stash dirty tree in prepare, align prompts to guides ([da6236b](https://github.com/shortcuts/radin/commit/da6236b8b00524648b56cd166392f506a77f0993))
* **state:** task-done rejects a commit that touches .claude/.radin/ ([921ad40](https://github.com/shortcuts/radin/commit/921ad40528a7cca7dd0e9a05ada5148320e561e7))
* tests slow ([7fbed1b](https://github.com/shortcuts/radin/commit/7fbed1bf4ccdb71b3d0ec52eaaf71a697210f798))
* **tests:** run the dispatcher test outside the repo ([e9a3c6b](https://github.com/shortcuts/radin/commit/e9a3c6b1e5469424f81976f7d35467057b24c118))
* tui in c ([de15702](https://github.com/shortcuts/radin/commit/de157020ad5090c38338ec930e4a9b96359750f0))
* **tui:** pad and truncate rows by display column ([490e03a](https://github.com/shortcuts/radin/commit/490e03ad558eeec29717344fb761bf310c2a906d))
* **tui:** wrap detail-pane lines instead of truncating them ([085b47c](https://github.com/shortcuts/radin/commit/085b47c4554fdfe171f78a3f91b0c4f9fad426cc))
* unbloat conditional load skill ([bf7827a](https://github.com/shortcuts/radin/commit/bf7827a9ec2c0301ef732952569a3d044bb1d6d4))
* update path ([b2bc59f](https://github.com/shortcuts/radin/commit/b2bc59f4e8b67e8aa38b990a0e125feb8e5a557c))

### Performance Improvements

* **backlog:** one awk pass per read verb instead of a fork per JSON field ([01c6758](https://github.com/shortcuts/radin/commit/01c67584a815087367a308af39918352606ebb8a))
* **execute:** move prompt assembly and post-dispatch bookkeeping to the CLI ([854481d](https://github.com/shortcuts/radin/commit/854481d1bd8485c0ea254030792fbfe42625c20c))
* **mock:** replace gh shell stub with compiled mock ([cf386c3](https://github.com/shortcuts/radin/commit/cf386c371b5cf4d0c2b9db833915cc1de3aa5f40))
* **plan:** skip thermo-nuclear in non-interactive plan review ([d81eb8f](https://github.com/shortcuts/radin/commit/d81eb8f629ec6455c506baa12c8cf83eea5a6e0d))
* **prompt:** inline the task body into the execution prompt ([850b8bd](https://github.com/shortcuts/radin/commit/850b8bd43456cf05572774e14727f93db73b33cf))
* **radin-execute:** drop ponytail ladder from Step 4a triage ([6a8939c](https://github.com/shortcuts/radin/commit/6a8939c43d4ee2d884aff0013336ea5bb6c0768a))
* **radin-execute:** re-run backlog meta only after planner ran ([9f74c6d](https://github.com/shortcuts/radin/commit/9f74c6d6ed305b1aebc6d8b418c0024bec48023b))
* resolve the namespace with one git call ([c4bbf3b](https://github.com/shortcuts/radin/commit/c4bbf3bed604c70fae1c225cf4d27e454654f5ba))
* **review:** run thermo-nuclear once per session ([a9e5f10](https://github.com/shortcuts/radin/commit/a9e5f1090d23dbbcd2c1fa1dd27af134f467fab6))
* **skills:** keep user-only skills out of the model listing ([e8687c2](https://github.com/shortcuts/radin/commit/e8687c2e246a82328a403265f483e6aba9c78d2c))
* **tui:** diff frames by row, flush in one sync write ([fa4d211](https://github.com/shortcuts/radin/commit/fa4d211b5fd4f0ac0b0c93271840f4d210d4dabb))
* **tui:** one frame per held-key burst instead of one per keypress ([f942acc](https://github.com/shortcuts/radin/commit/f942accbd13efa9f08cfc3fe8ddd04b58215e9d5))
* **tui:** read meta once per load, cache built detail ([606a1c0](https://github.com/shortcuts/radin/commit/606a1c04bc7c424925a222807c031532664c38c5))

### Code Refactoring

* **backlog:** move the five parsed task labels onto the index line ([13af7f9](https://github.com/shortcuts/radin/commit/13af7f9f020f1d07e107d7fa57e3d0dc88f09fe0))
