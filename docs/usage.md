# Using MLO Merger From A FiveM Resource

This guide shows how a FiveM resource calls the `mlo_merger` executable to show
nearby YMAP changes in NUI and to write overwrites that leave chosen changes out
of the merge. See the [command reference](reference.md) for every option and
[ARCHITECTURE](ARCHITECTURE.md) for the workflow.

## Types

The JSON files and outputs below have TypeScript types in `asset/gen_mlo_merger.ts`.
It is included in release archives; in a checkout, generate it with `cargo export-types`.

Release archives also contain `release.json`, naming the build they hold:

```json
{
  "name": "mlo_merger",
  "version": "2.0.0",
  "tag": "v2.0.0",
  "commit": "<commit SHA>",
  "repository": "https://github.com/nnnnusui/mlo_merger",
  "release_url": "https://github.com/nnnnusui/mlo_merger/releases/tag/v2.0.0",
  "targets": ["aarch64-apple-darwin", "x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"]
}
```

`targets` lists the platforms whose executables the archive holds: one in a platform
archive, every one in `mlo_merger-all-<tag>.zip`. `mlo_merger-all-<tag>.zip` also holds the browser build
in `web/`, described under `web` in its `release.json`; see [Browser build](web.md).

| Data | Type |
|---|---|
| Stream-file bounds index | `RTreeIndex`, `RTreeItem`, `RTreeInput` |
| `--read` stdout | `ReadResult`, `ReadFileResult`, `ReadOrigin` |
| `--read` JSON documents | `YmapReadDocument`, `ReadFingerprint`, `Ymap`, `YmapEntity`, `Position`, `Rotation`, `YbnReadDocument`, `YbnReadBound`, `YbnReadChild`, `YbnReadGeometry`, `YbnReadMaterial`, `YbnReadPolygon`, `CollisionFlags`, `NamedFlags` |
| Source-cache diff documents | `YmapComparisonDiff`, `ComparedFile`, `YmapDiffFields`, `YmapEntityDiff`, `YmapEntityFieldDiff`, `YbnComparisonDiff`, `YbnDiffFields`, `YbnPolygonsDiff` |
| Changes carried to newer DLC generations | `YmapPropagatedDiff`, `YbnPropagatedDiff`, `PropagationOrigin`, `LeftBehind`, `LeftBehindReason` |
| LOD light pair documents | `YmapImplied`, `YmapImpliedPartner` |
| Vanilla generations | `GenerationIndex`, `YmapGenerationIndex`, `YbnGenerationIndex`, `Family`, `Generation`, `UnitRef`, `GenerationUnit`, `YbnCandidates`, `YbnCandidate` |
| Repeated YBN polygons | `YbnRepeatIndex`, `YbnRepeatCount`, `YbnRepeatsReport` |
| Vanilla archives the game loads | `DlcActivity`, `ArchiveActivity`, `FileActivity`, `PackActivity`, `Unloaded`, `ChangeSetRef` |
| Overwrite documents | `StreamFileOverwrite`, `OverwriteFingerprint`, `YmapDiffSkip`, `VanillaOverwrite` |
| Overwrite cache | `AddedStreamFiles`, `AddedStreamFile`, `AddedStreamFileSource`, `LeftOutAddition`, `AddedItem`, `OverwriteWarnings`, `SourceUpdate`, `SourceVersion`, `SourceUpdateOutcome` |
| Pipeline stdout | `PipelineReport`, `PipelineChanges`, `StoreChanges`, `OverwriteWarnings`, `IgnoredOverwrite`, `IgnoredOverwriteReason` |
| Merge report | `MergeReportIndex`, `ReportedFile`, `ReportedOutput`, `YmapMergeReport`, `EntityReport`, `ReportedChange`, `ReportedKind`, `ChangeSource`, `IgnoredChange`, `IgnoredReason` |

```typescript
import type {
  OverwriteFingerprint, PipelineReport, ReadResult, RTreeIndex, StreamFileOverwrite, Ymap,
  YmapComparisonDiff, YmapDiffSkip, YmapEntity, YmapEntityDiff, YmapReadDocument,
} from "./gen_mlo_merger";
```

The examples below copy it to `shared/gen_mlo_merger.ts`.

## Running The Executable

Start the executable from server-side code with `spawn` (spawnProcess).

- Always pass an operation flag, followed by its options. Without arguments the executable
  opens the vanilla generator GUI; run the pipeline as `mlo_merger --pipeline`. `--asset`,
  `--config`, `--log-dir` and `--no-log-file` go before or after the operation and its options.
- Set the working directory to the directory containing `asset/`. Every path
  below, and every command default, is relative to it. Map defaults sit in `asset/map/`,
  besides the shared `asset/vanilla/`, `asset/config.toml` and `asset/log/`. `--asset DIR`
  puts every default under `DIR` instead of `asset/`; an option given for one path still
  overrides its default.
- Paths recorded in the JSON files are relative to the store holding each file (see
  [Recorded Paths](#recorded-paths)), so they stay valid when `asset/` moves. Command results
  on stdout name files as the command was given them.
- stdout carries only the command's result; `--read` and the pipeline each print one
  line of JSON.
- stderr carries progress logs, warnings and errors at `info` and above (`RUST_LOG` sets the
  level). `asset/log/mlo_merger_{timestamp}.log` also holds `debug` logs, such as merge and
  YMAP comparison details. The log file is only created when the run logs something. `--log-dir` sets its directory; `--no-log-file` disables it.
- A failed command exits with code `1`; its last stderr line is the error.
- Commands never prompt. Pipeline commands also accept `-y`.

```typescript
// server/merger.ts
import { spawn } from "child_process";

const MERGER = "C:/tools/mlo_merger/mlo_merger.exe";
export const MERGER_CWD = "C:/tools/mlo_merger"; // contains asset/

export interface MergerOutput {
  stdout: string;
  stderr: string;
}

export function runMerger(args: string[]): Promise<MergerOutput> {
  return new Promise((resolve, reject) => {
    const child = spawn(MERGER, args, { cwd: MERGER_CWD, windowsHide: true });
    let stdout = "";
    let stderr = "";
    child.stdout.on("data", (chunk: Buffer) => (stdout += chunk));
    child.stderr.on("data", (chunk: Buffer) => (stderr += chunk));
    child.on("error", reject);
    child.on("close", (code) =>
      code === 0 ? resolve({ stdout, stderr }) : reject(new Error(stderr.trim().split("\n").pop()))
    );
  });
}
```

### Game Build

Pass the game build the server's clients run, the value `GetGameBuildNumber()` returns on
a client, as `--gamebuild` to every command that runs the vanilla-cache step: the pipeline,
`--generate-vanilla-cache`, `--generate-source-cache` and `--merge`. The vanilla cache and
merge then use vanilla files as of that build, so they match `sv_enforceGameBuild`. On the
server `GetGameBuildNumber()` returns `0`, so a client has to send the value.

- Omit `--gamebuild` when the value is `0` (unknown); the vanilla cache then uses the
  latest installed stage.
- Pass the same value to every run. A run without it, or with another build, rebuilds the
  vanilla cache for that build.
- A build that is not listed under `[gamebuild]` in the config file (see
  [Matching Configuration](reference.md#matching-configuration)) uses the closest listed
  build below it and logs a warning; add it there when FiveM supports a new build.

```typescript
// server/merger.ts
/** `--gamebuild` for a client's `GetGameBuildNumber()`; none for 0 (unknown). */
export const gameBuildArgs = (build: number): string[] =>
  build > 0 ? ["--gamebuild", String(build)] : [];
```

Paths below are defaults.

## Recorded Paths

Every path recorded in a JSON file is relative to a store, so the files stay valid when
`asset/` is moved or the stores are named by other paths; only their contents decide whether
a stage reuses its output. The one exception is the vanilla cache's path to the vanilla
archive, which is absolute when the two are on different drives.

| Path relative to | Recorded for |
|---|---|
| The source cache (`asset/map/source-cache`) | Source files moved into the cache: `resources/{resource}/{stream path}`; and `hash_names.json` |
| The source root (`asset/map/source`) | Resources (their IDs), source files left in them, and each source's original path |
| The vanilla cache (`asset/map/vanilla-cache`) | The vanilla archive the cache was built from (`vanilla_dir` in its `cache_info.json`, absolute only when the two share no root) |
| The vanilla archive (`asset/vanilla`) | Latest vanilla files and vanilla versions read by `--read`: `{version}/{extension}/{file name}`; and `hash_names.json` |
| The merge output (`asset/map/merged`) | Merged files: `{extension}/{file name}` |

A bounds index's `path` and a merge input's `path` name the file relative to its own store:
a latest vanilla file relative to the vanilla archive, a source file moved into the cache
relative to the source cache, otherwise relative to the source root. `originalPath` and a merge input's `original_path` are always relative to the
source root.

## Commands And Files

| Step | Arguments | Result | Files to read afterwards |
|---|---|---|---|
| Index file bounds | none; written by vanilla-cache, source-cache and merge runs | | `asset/{vanilla-cache,source-cache,merged}/stream_file_rtree.json` (`RTreeIndex`) |
| Convert stream files to JSON | `--read FILE` | `ReadResult` | each `files[].output` (`YmapReadDocument`, or `YbnReadDocument` for a YBN) |
| Inspect differences | none; written by source-cache generation | | `asset/map/source-cache/diff/{resource}/{stream_path}.diff.json` (`YmapComparisonDiff`) |
| Inspect which vanilla YMAPs the game loads | none; written by vanilla-cache generation | | `asset/map/vanilla-cache/dlc_activity.json` (`DlcActivity`); see [Loaded Vanilla YMAPs](#loaded-vanilla-ymaps) |
| Inspect what keeps a resource's LOD light pairs in step | none; written by source-cache generation | | `asset/map/source-cache/implied/{resource}/{stream_path}.json` (`YmapImplied`) |
| Inspect which vanilla YMAP the game loads in place of another | none; written by vanilla-cache generation | | `asset/map/vanilla-cache/generations.json` (`GenerationIndex`) and `ymap_generations.json` (`YmapGenerationIndex`), then `asset/map/vanilla-cache/generation-units/{key}.json` (`GenerationUnit`) for the items paired; see [DLC Generations](#dlc-generations) |
| Inspect changes carried to other DLC generations | none; written by merge | | `asset/map/merged/generations/{resource}/{version}/{file_name}.diff.json` (`YmapPropagatedDiff`); each carried item's `reason` names the item it came from; `asset/map/merged/generations/left_behind.json` (`LeftBehind[]`) lists the changes carried nowhere |
| Inspect vanilla version differences | none; vanilla-cache generation would write them, but it is currently disabled | | `asset/map/vanilla-cache/ymap_versions.json` (`VanillaYmapVersionIndex`), then `asset/map/vanilla-cache/diff/{version}/ymap/{name}.diff.json` (`VanillaYmapDiff`) for each version after a YMAP's first |
| Apply overwrites | `--pipeline`, or `--merge` then `--deploy` | `PipelineReport` (pipeline only) | `asset/map/merged/report/index.json` (`MergeReportIndex`), then `asset/map/merged/report/vanilla/{version}/ymap/{file_name}.json` (`YmapMergeReport`); see [Merge Report](reference.md#merge-report) |
| Inspect the repeated polygons left out of YBNs | none; written by vanilla-cache generation and merges | | `asset/map/vanilla-cache/ybn_repeats.json` (`YbnRepeatIndex`) and `asset/map/merged/report/ybn_repeats.json` (`YbnRepeatsReport`); see [YBN](reference.md#ybn) |
| Check overwrites | `--generate-overwrite-cache`; also run by `--merge` and `--pipeline` | | `asset/map/overwrite-cache/warnings.json` (`OverwriteWarnings`), `asset/map/overwrite-cache/added_stream_files.json` (`AddedStreamFiles`) |

### Stream-File Bounds Indexes

Each store keeps the bounds of its stream files in its own `stream_file_rtree.json`, written
when the store is built (by its own command or by the pipeline):

| Index | Files | Listed from | Rebuilt after |
|---|---|---|---|
| `asset/map/vanilla-cache/stream_file_rtree.json` | latest vanilla files | `asset/map/vanilla-cache/cache_info.json` | a vanilla-cache update |
| `asset/map/source-cache/stream_file_rtree.json` | inventoried source stream files, in source or moved into the cache | `asset/map/source-cache/cache_info.json` | a source-cache update |
| `asset/map/merged/stream_file_rtree.json` | merged files | `asset/map/merged/cache_info.json` | a merge that changed output |

Each `RTreeIndex` has `ymap` and `ybn` arrays of `RTreeItem`s with RBush-compatible
`minX`/`minY`/`maxX`/`maxY`, plus `minZ`/`maxZ`, the file `name` and `path`, the `resource`
ID (and `originalPath`, relative to the source root, when moved into the cache) for source
files, and the `version` for
vanilla files. Its `input` records the fingerprint of the metadata it was listed from.

A vanilla item's `version` is the version folder holding the file, the same value `--read`
reports as `origin.Vanilla.version`, so once read its document is
`asset/map/read-cache/vanilla/{version}/ymap/{name}.json`. `--read` reads vanilla as of the stage
the vanilla cache was built for, so the two agree whichever `--gamebuild` the pipeline ran
with.

An index is rewritten only when that metadata changed, or when the index is missing or of an
earlier layout, so a run that reuses its store also creates the index of an existing store.
An index that changed has a new `timestamp`; reload an index when its file changed. Source
files outside the inventory, such as YMAPs outside `stream/`, are not indexed, and source
changes appear only after the source cache is updated. Files whose bounds cannot be read are
left out with a warning.

Load the result into RBush, or filter it directly, to find the files at a position.

### Loaded Vanilla YMAPs

`asset/map/vanilla-cache/dlc_activity.json` (`DlcActivity`), written with the vanilla cache,
tells which archives the game loads at the stage the cache was built for, after every DLC
pack's change sets (see [Newer DLC Generations](reference.md#newer-dlc-generations)):

- `archives` keys each archive holding vanilla YMAPs by its path as the packs' `content.xml`
  spells it. `unloaded` says why the game does not load it, and is absent when it does;
  `additive` says why it loads beside the archives it would otherwise replace;
  `ymaps` lists the latest YMAPs it holds.
- `files` keys every version of every vanilla YMAP by its path in the vanilla archive,
  `{version}/ymap/{file_name}`, the version `--read` reports, with the key of its archive in
  `archives` and whether it is the latest version of its name. The game reads a version
  when it is the latest and its archive is loaded. Whether a version is loaded is decided by
  its archive, so every YMAP an archive holds shares the archive's `unloaded`.
- `packs` lists the packs applied, in stage order, with the change sets the game executes.

```typescript
// server/vanilla.ts
import { readFile } from "node:fs/promises";
import type { DlcActivity, Unloaded } from "../shared/gen_mlo_merger";

const activity: DlcActivity = JSON.parse(
  await readFile("asset/map/vanilla-cache/dlc_activity.json", "utf8"),
);

/** Why the game does not load the vanilla YMAP version `path`, such as
 * `0000-base/ymap/sc1_18_strm_0.ymap`: `null` when it loads it, `undefined` when no stage
 * applied holds it. */
export const unloaded = (path: string): Unloaded | null | undefined => {
  const file = activity.files[path];
  return file && (activity.archives[file.archive].unloaded ?? null);
};

/** The versions of the vanilla YMAP `fileName`, oldest first, such as `["0000-base"]` for
 * `ap1_01_a.ymap`. */
export const versionsOf = (fileName: string): string[] => {
  const suffix = `/ymap/${fileName.toLowerCase()}`;
  return Object.keys(activity.files)
    .filter((path) => path.endsWith(suffix))
    .map((path) => path.slice(0, -suffix.length))
    .sort();
};

/** Whether the game reads the vanilla YMAP version `path`: the latest of its name, loaded. */
export const isRead = (path: string): boolean =>
  activity.files[path]?.latest === true && unloaded(path) === null;

/** The YMAP versions of stage `version`, such as `0000-base`, the game does not load, with why. */
export const unloadedInStage = (version: string): [string, Unloaded][] =>
  Object.entries(activity.files).flatMap(([path, file]) => {
    const why = activity.archives[file.archive].unloaded;
    return path.startsWith(`${version}/`) && why ? [[path, why] as [string, Unloaded]] : [];
  });
```

### DLC Generations

Three files of `asset/map/vanilla-cache` tell, for the game build the vanilla cache was built
for, which vanilla files the game loads, and which it loads in place of one it does not (see
[Newer DLC Generations](reference.md#newer-dlc-generations)):

- `generations.json` (`GenerationIndex`): `inactive` lists the stream files the game does
  not load, by lowercase file name, with why; `newer_than_build` those of them first shipped
  after the build.
- `ymap_generations.json` (`YmapGenerationIndex`): `families` groups the YMAPs of all
  generations of one name. Each family lists its
  `generations`, oldest first, each with its prefix, the stage first shipping it and its
  YMAPs, a `distlodlights_*` YMAP standing for its LOD light pair. `successors` maps each
  YMAP not loaded to the loaded YMAP holding its items, and `units` names the
  `generation-units/{key}.json` pairing the items of an older and a newer generation by
  their indices.
- `ybn_generations.json` (`YbnGenerationIndex`): `families` groups YBNs alike, keyed with
  their collision variant marker such as `hi@`, without `units` or `successors`.
  `candidates` maps each YBN the game does not load to its box and the loaded YBNs its
  changes are carried to, each with its box and the share of the YBN's box it `covers`, most
  covering first (see [YBN Generations](reference.md#ybn-generations)).

A merge deploys no YMAP with a successor and carries the changes a resource makes to it to
the successor: the merge report gives `superseded_by` for such a YMAP, and lists the changes
carried nowhere.

```typescript
// server/generations.ts
import { readFile } from "node:fs/promises";
import type {
  Generation,
  GenerationIndex,
  YmapGenerationIndex,
} from "../shared/gen_mlo_merger";

const read = async <T>(file: string): Promise<T> =>
  JSON.parse(await readFile(`asset/map/vanilla-cache/${file}`, "utf8"));
const index = await read<GenerationIndex>("generations.json");
const ymaps = await read<YmapGenerationIndex>("ymap_generations.json");

/** The `lodlights_*` name of the pair a `distlodlights_*` name stands for, and back. */
const partner = (name: string): string | undefined =>
  name.includes("distlodlights_")
    ? name.replace("distlodlights_", "lodlights_")
    : name.includes("lodlights_")
      ? name.replace("lodlights_", "distlodlights_")
      : undefined;

/** `name` as families list it: a LOD light pair by its `distlodlights_*` YMAP. */
const listedName = (name: string): string =>
  name.includes("distlodlights_") || !name.includes("lodlights_") ? name : partner(name)!;

/** The generation of the vanilla YMAP `fileName`, such as `{ prefix: "hei", first_version:
 * "0012-mpheist", … }` for `hei_ap1_01_a.ymap`, with its family's key; `undefined` when no
 * family lists it. `position` is its index among the family's generations, oldest first. */
export const generationOf = (
  fileName: string,
): { family: string; position: number; generation: Generation } | undefined => {
  const listed = listedName(fileName.toLowerCase());
  for (const [family, { generations }] of Object.entries(ymaps.families)) {
    const position = generations.findIndex((generation) => generation.files.includes(listed));
    if (position >= 0) {
      return { family, position, generation: generations[position] };
    }
  }
  return undefined;
};

/** The vanilla YMAP the game loads in place of `fileName`, such as
 * `hei_lodlights_medium031.ymap`: itself when the game loads it, `null` when no loaded YMAP
 * holds its items. */
export const loadedInPlaceOf = (fileName: string): string | null => {
  const name = fileName.toLowerCase();
  if (!(name in index.inactive)) {
    return name;
  }
  const listed = listedName(name);
  for (const family of Object.values(ymaps.families)) {
    const successor = family.successors[listed];
    if (successor) {
      return listed === name ? successor : partner(successor)!;
    }
  }
  return null;
};

/** Whether `fileName` is first shipped after the game build the cache was built for. */
export const isNewerThanBuild = (fileName: string): boolean =>
  index.newer_than_build.includes(fileName.toLowerCase());
```

### `--read`

```bash
mlo_merger --read hei_ch1_11.ymap
mlo_merger --read hei_ch1_11.ymap hei_ch1_12.ymap
```

Given only file names, `--read` reads each file from every resource holding it and from
vanilla. The last stdout line is a `ReadResult`:

```json
{"files":[
  {"origin":{"Resource":{"resource":"sample_resource_a","stream_path":"hei_ch1_11.ymap"}},
   "input":"asset/map/source-cache/resources/sample_resource_a/hei_ch1_11.ymap",
   "output":"asset/map/read-cache/resources/sample_resource_a/hei_ch1_11.ymap.json","updated":true},
  {"origin":{"Vanilla":{"version":"0012-mpheist","file_name":"hei_ch1_11.ymap"}},
   "input":"asset/vanilla/0012-mpheist/ymap/hei_ch1_11.ymap",
   "output":"asset/map/read-cache/vanilla/0012-mpheist/ymap/hei_ch1_11.ymap.json","updated":false}
]}
```

- `output` is the `YmapReadDocument` to read; its `model` is the `Ymap`.
- `entity_lod_parents` lists entities with a non-negative `parent_index`. Each
  `child_entity_index` indexes `model.entities`; `parent` is either `null` when the
  reference could not be resolved, or an object with `scope` (`"self"` or `"parent"`)
  and `entity_index` in the corresponding YMAP's `model.entities`. Entities without
  a parent index are omitted. A warning identifies unresolved references.
- For `"parent"`, read `model.parent` from the same resource when available, otherwise
  from vanilla at the selected stage. Parent YMAPs are consulted even if they were not
  selected for output. Historical resource files use the current resource's parent.
  Resolve the referenced YMAP at the same stage when traversing the relationships.
- `updated` tells whether the JSON was rewritten; either way it describes the file.
- For `origin.Resource`, `resource` (the resource directory name) and `stream_path`
  (the path below `stream/`) also key the diff document and the overwrite.
- For `origin.Vanilla`, `version` is the version folder holding the file: the last version,
  up to the stage read, that changed it, not necessarily that stage itself. Its document
  sits under that folder in `asset/map/read-cache/vanilla`.
- Vanilla is read as of the stage the vanilla cache was built for, the game build the last
  pipeline ran with, so it is the vanilla the merge used; pass `--gamebuild` to read another
  build's.
- If a resource holds several files with that name, the command fails and writes nothing.
  Read them individually with `--resource NAME stream/relative/path.ymap`.
- Several names are read in one run, in the order given. If any name matches no file or is
  ambiguous, the whole command fails and writes nothing, so read names one at a time when
  some may be missing.
- `--read --resource NAME --version SHA256 FILE` reads the earlier version with that SHA-256
  of a resource's file, which the source cache keeps in its history, as
  `origin.History`, to `asset/map/read-cache/history/{resource}/{stream_path}/{sha256}.ymap.json`.
- `--read --all` reads every stream file it supports of every resource and of vanilla, for
  tools that want all documents up front.

A YBN's `output` is a `YbnReadDocument`; its `model` is the root bound:

```json
{"kind":"Composite","box_min":[-12.5,-8.0,-1.0],"box_max":[12.5,8.0,6.0],"children":[
  {"flags":{"type":{"value":62,"names":["MAP_WEAPON","MAP_DYNAMIC","MAP_ANIMAL","MAP_COVER","MAP_VEHICLE"]},
            "include":{"value":512,"names":["PED"]}},
   "transform":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1],
   "bound":{"kind":"GeometryBVH","box_min":[-12.5,-8.0,-1.0],"box_max":[12.5,8.0,6.0],
     "geometry":{
       "vertices":[[0,0,0],[1,0,0],[0,1,0]],
       "materials":[{"kind":1,"procedural_id":0,"room_id":0,"ped_density":0,
                     "flags":{"value":1,"names":["STAIRS"]},"colour":null,"unknown":0}],
       "polygons":[{"type":"triangle","vertices":[0,1,2],"material":0}]}}}
]}
```

- `children` lists a composite's slots in order; `bound` is `null` for an empty slot. Each
  child's `flags` are the pair of collision flags the YBN diff groups polygons by: `type`,
  what the child's collision is, and `include`, what it collides with. `value` holds the bits
  and `names` the names of those set, after CodeWalker's `EBoundCompositeFlags`.
- `transform` is the column-major matrix from the child's coordinates to the composite's.
- A geometry's `vertices` are positions in its bound's coordinates. `polygons` index them and
  `materials`: a `triangle` lists its corners in winding order (with `vertex_flags` when a
  corner flag is set), a `box` four reference corners, a `sphere` its centre `vertex`, a
  `capsule` or `cylinder` its axis endpoints; the last three carry a `radius`.
- A material's `kind` is the index of its surface type in the game's `materials.dat`, and
  `surface` that type's name, such as `CONCRETE`, when the vanilla cache holds the names
  (`materials.json`); its `flags` are named after CodeWalker's `EBoundMaterialFlags` without
  the `FLAG_` prefix.

### How Diff Documents Compose

Every `.diff.json` holds differences from a base, and the merge composes them. Each kind has
its own base:

| Document | Base | Holds |
|---|---|---|
| `asset/map/source-cache/diff/{resource}/{stream_path}.diff.json` | The resource's baseline YMAP: the vanilla YMAP of that name, an empty YMAP, or the base source's YMAP | `diffs`, the resource's differences |
| `asset/map/overwrite/resources/{resource}/{stream_path}.diff.json` | The source-cache diff document at the same path | `skip`, the differences of that document to cancel |
| `asset/map/overwrite/vanilla/{version}/ymap/{file_name}.diff.json` | The latest vanilla YMAP, `{version}/ymap/{file_name}` in the vanilla archive | `diffs`, differences of its own |

- A diff document leads from its `base` file to its `target` file. Array differences name
  base items by `base_index`, so the diffs of several resources from one base combine
  without their indices conflicting, and name where the target file has an item by
  `target_index`, which picks out one item of one diff.
- A resource overwrite is a diff of a diff. It sits at the same relative path as the diff
  document it applies to, is tied to that document's files by its `target` and `base`
  fingerprints, and its `skip` cancels any of the document's differences, from whole
  fields and array items down to single changes within an item; `ignore` cancels the file
  whole. It adds no differences of its own.
- The merge applies to each base YMAP every resource's diff, with that resource's
  overwrite applied, in merge order, then the vanilla overwrite as the last source. Where
  sources change the same item, the merge policy decides (see
  [Combining Sources](reference.md#combining-sources)); an overwrite does not override it.

### Diff Documents

Source-cache generation writes one diff document for every source YMAP: against the vanilla
YMAP it replaces, or, for a YMAP the resource adds, against its baseline (see
[Added Stream Files](reference.md#added-stream-files)); and one for every source YBN named after
a vanilla YBN (see [YBN Differences](#ybn-differences)):

```text
asset/map/source-cache/diff/{resource}/{stream_path}.diff.json
```

- `diffs` holds the resource's differences from vanilla. Overwrite `skip` selectors pick
  entries from it.
- `target` is the source YMAP and `base` its baseline, the YMAP the differences are taken
  from. Copy `target.sha256`/`size` and `base.sha256`/`size` into the overwrite unchanged.
  `target.path` and `base.path` name the files relative to their stores, such as
  `resources/{resource}/{stream_path}` and `{version}/ymap/{file_name}` in the vanilla archive.
  For an added YMAP,
  `base.path` is empty: it is compared with an empty YMAP.
- Array differences are `Added`, `Removed`, `Modified` (and `Replaced` for non-entity arrays),
  except `occlude_models` (see [Occlude Model Differences](#occlude-model-differences)).
  `base_index` indexes the baseline (vanilla) model and `target_index` the source model:
  `Removed` and `Replaced` name their item by `base_index`, `Modified` by both, and `Added`
  by `target_index`, with `anchor_base_index`, the baseline item it is placed after (`null`
  when first). Added entities carry their whole entity, including its `guid`.
- Select an addition by its `target_index`, which names exactly one item of the source
  file: `{ "Added": { "target_index": 12 } }`. A GUID, as in
  `{ "Added": { "entity": { "guid": ... } } }`, selects every addition with that GUID, so
  it is not unique when entities share one or have none (`0`).
- An added YMAP's diff lists each of its items as `Added`. When several resources add a
  YMAP of that name, only the merged resources' overwrites apply; the others' are listed
  as `missing_source`.
- YMAPs without a diff document, such as those whose diff could not be taken, cannot be
  overwritten.

#### YBN Differences

A YBN's diff document (`YbnComparisonDiff`) has `target`, `base` and the `tolerance`
(`ybn_position`) it was taken with, and its `diffs` list, per collision flags pair of the
geometry children, the polygons `removed` from vanilla and `added` by the source (see
[YBN](reference.md#ybn)). A polygon is written resolved: its `shape` (`type` and positions), its
`material`, its `material_colour` and its `vertex_colours`.

```json
"diffs": {
  "polygons": [
    {
      "flags": [62, 133414592],
      "removed": [
        {
          "shape": { "type": "triangle", "vertices": [[1.0, 2.0, 30.0], [3.0, 2.0, 30.0], [1.0, 4.0, 30.0]], "vertex_flags": [false, false, false] },
          "material": { "kind": 1, "procedural_id": 0, "room_id": 0, "ped_density": 0, "flags": 0, "colour_index": 0, "unknown": 0 },
          "material_colour": null,
          "vertex_colours": []
        }
      ],
      "added": [
        {
          "shape": { "type": "box", "vertices": [[5.0, 5.0, 30.0], [6.0, 6.0, 30.0], [5.0, 6.0, 31.0], [6.0, 5.0, 31.0]] },
          "material": { "kind": 1, "procedural_id": 0, "room_id": 0, "ped_density": 0, "flags": 0, "colour_index": 0, "unknown": 0 },
          "material_colour": null,
          "vertex_colours": []
        }
      ]
    }
  ]
}
```

`removed_children` and `added_children` list the children compared whole, with their `flags`
and `transform`.

#### Occlude Model Differences

`occlude_models` lists, per model `flags` value whose triangles change, the triangles
`removed` from the baseline and `added` by the source, each as its three corners in winding
order (see [Occlude Model Triangles](reference.md#occlude-model-triangles)). A list left
empty is omitted. Overwrites select within a group as
[Overwrite Documents](#overwrite-documents) describes.

```json
"occlude_models": [
  {
    "flags": 0,
    "removed": [
      {
        "corner_1": { "x": 100.0, "y": 200.0, "z": 30.0 },
        "corner_2": { "x": 108.0, "y": 200.0, "z": 30.0 },
        "corner_3": { "x": 108.0, "y": 200.0, "z": 36.0 }
      }
    ],
    "added": [
      {
        "corner_1": { "x": 108.0, "y": 200.0, "z": 30.0 },
        "corner_2": { "x": 116.0, "y": 200.0, "z": 30.0 },
        "corner_3": { "x": 116.0, "y": 200.0, "z": 36.0 }
      }
    ]
  }
]
```

### Overwrite Documents

```text
asset/map/overwrite/resources/{resource}/{stream_path}.diff.json
```

A resource overwrite cancels differences of the diff document at the same path (see
[How Diff Documents Compose](#how-diff-documents-compose)).

```json
{
  "schema_version": 2,
  "target": { "sha256": "<diff document target.sha256>", "size": 5638 },
  "base":   { "sha256": "<diff document base.sha256>",   "size": 5675 },
  "skip": {
    "entities": [
      { "Modified": { "base_index": 0, "changes": { "position": true } } },
      { "Added": { "target_index": 12 } }
    ],
    "box_occluders": [{ "Removed": { "base_index": 0 } }]
  }
}
```

- There is one document per stream file, at the same relative path as its diff document
  (`asset/map/source-cache/diff/{resource}/{stream_path}.diff.json`, or the overwrite cache's).
  Resource names and stream paths are matched case-insensitively.
- `{ "schema_version": 2, "ignore": true }` leaves the stream file out of the merge whole,
  whatever it holds; it needs no fingerprints. For a YMAP several resources add, the file is
  also left out of the choice of which one wins. When nothing merged takes its name, the file
  is deployed from its resource.
- In an object, `true` leaves out a field's whole difference; a nested selector leaves out
  only the parts it names.
- In an array, a selector leaves out the entries whose written fields all match. With
  `changes`, only the named changes are left out rather than the whole entry.
- In `occlude_models` (see [Occlude Model Differences](#occlude-model-differences)), a
  group's `flags` names it, and its `removed` and `added` arrays select triangles within it:

  | `skip.occlude_models` entry | Leaves out |
  |---|---|
  | `{ "flags": 0, "removed": [<triangle>] }` | The removal of that triangle from the models with flags 0 |
  | `{ "flags": 0, "added": [<triangle>, <triangle>] }` | The additions of those triangles |
  | `{ "flags": 0, "removed": [{ "corner_1": { "x": 100.0, "y": 200.0, "z": 30.0 } }] }` | Every removal of a triangle with that first corner |
  | `{ "flags": 0, "removed": true }` | Every removal in the group, keeping its additions |
  | `{ "flags": 0 }` | The whole group |

  Copy triangles from the diff document as they are written there: selectors match corners
  in their written order.
- In a YBN's `polygons` (see [YBN Differences](#ybn-differences)), a group's `flags` pair names
  it, and its `removed` and `added` arrays select polygons within it the same way:
  `{ "polygons": [{ "flags": [62, 133414592], "added": [{ "shape": { "type": "box" } }] }] }`
  leaves out every box that group adds.
- An overwrite whose `target` or `base` no longer matches the current files is not
  applied. The pipeline lists it in `ignored_overwrites` (see
  [Pipeline Output](#pipeline-output)) on every run until it is rewritten from the new diff
  document.

See [docs/sample/overwrite](sample/overwrite/README.md) for complete examples.

### Vanilla Overwrite Documents

```text
asset/map/overwrite/vanilla/{version}/ymap/{file_name}.diff.json
```

A vanilla overwrite is a diff document of its own against a latest vanilla YMAP, merged
after every resource's (see [How Diff Documents Compose](#how-diff-documents-compose)).
Its path is the file's path in the vanilla archive, `{version}/ymap/{file_name}`, with
`.diff.json` appended: `{version}` is the stage folder holding the latest file, the
`origin.Vanilla.version` `--read` reports for it. When the title update's patch of a DLC pack
(`update/update.rpf/dlc_patch/{pack}/`) replaces the file, the latest file is the patch's,
at `{version}/update_rpf/{build}/ymap/{file_name}` in the vanilla archive, but the overwrite
is still written at `{version}/ymap/{file_name}.diff.json`, the version `--read` reports: it
is matched and applied against the patch's file, the one the game loads and `--read`
returns. `base` is that file's fingerprint (`source.sha256` and `source.size` of `--read`'s
document), not the pack's own copy's. A directory such as `{version}/update_rpf/` in the
overwrites is ignored with a warning.

```json
{
  "schema_version": 2,
  "base": { "sha256": "<latest vanilla file sha256>", "size": 5675 },
  "diffs": {
    "entities": [{ "Removed": { "base_index": 3 } }]
  }
}
```

- `diffs` is written in the same shape as a diff document's `diffs`, against the latest vanilla
  model (`--read` returns it with its fingerprint): `base_index` indexes the vanilla model.
  `target_index` names no file here and is left out.
- It is merged as the last source, after every resource's diff with its resource overwrite
  applied. The merge policy still decides: a removal wins, and otherwise a resource's earlier
  change to the same item wins over the overwrite.
- Name, flags, extents, block, the distant LOD light counts and physics dictionary removals
  are left out of every resource's diff but apply from the vanilla overwrite. To keep a
  resource's extents, for example, copy its `streaming_extents_*`/`entities_extents_*`
  differences from the resource's diff document into the vanilla overwrite. The value is
  tied only to the vanilla file, so it is not updated when the resource changes.
- Entities' `num_children` is left out: the merge counts each parent's children, so removing
  a child, as here, updates its parent's count, in whichever YMAP the parent is. A parent
  left without children is removed, as are its own parents left without children by that.
- A vanilla YMAP with an overwrite is merged even when no resource replaces it.
- An overwrite whose `{version}` is not the latest file's, as after a game update or with
  another `--gamebuild`, or whose `base` no longer matches the latest vanilla file, is not
  applied and is listed in the pipeline's `ignored_overwrites`. Another `--gamebuild` may take
  another version of the title update's patch of the pack, or none, under the same
  `{version}`: `base` then no longer matches, and the overwrite is listed as
  `vanilla_changed`. Write it for the new version
  after a vanilla update. Overwrites of several versions of a file can be kept side by side;
  only the latest version's applies.

### Added Stream Files Several Resources Ship

A stream file no vanilla file is named after is compared with an empty file of its format, so
its source-cache diff document lists everything in it as additions. When several resources ship
one, every version is merged (YMAPs only, so far):

- Versions are merged from the resource whose name sorts last (the one loaded last), which
  wins where they conflict. `asset/map/overwrite-cache/added_stream_files.json`
  (`AddedStreamFiles`) lists each added file's `sources` in that order and every resource
  shipping it (`shipped_by`).
- An addition an earlier version makes already is left out; for a YMAP:

  | Item | Left out when an earlier version adds |
  |---|---|
  | Entity | An entity with the same GUID, not 0 and given to no other entity of either version, even with other values; or one of the same type, archetype and LOD level at the same position, within the `ymap` [matching tolerance](reference.md#matching-configuration), whatever its rotation, scale and GUID. Children pointing at it, in its YMAP or another, point at the kept one. One with a GUID is kept when the earlier entity has none, which children could not point at |
  | Box occluder, grass batch, time-cycle modifier, car generator | An equal item, within the [matching tolerances](reference.md#matching-configuration) |
  | Occlude model triangle | The same triangle (as for every merge) |
  | Physics dictionary, prop instance name | The same name (as for every merge) |
  | LOD light, distant LOD light | Never: they pair by index across the two YMAPs of a LOD light pair |

- The extents cover every version's. Name, flags and block come from the first version.
- Leave out what remains doubled with a resource overwrite written from that resource's
  source-cache diff document, as for any source, or leave a version out with `ignore`.
- `added_stream_files.json` lists each addition left out in the file's `left_out`. It names the stream file
  and the item, by its array (as diff documents name it) and its index in that file, with the
  item of an earlier version kept in its place:

  ```json
  "left_out": [
    {
      "resource": "smpl_custom_props", "stream_path": "smpl_custom_01.ymap",
      "field": "entities", "index": 1,
      "kept": {
        "resource": "smpl_custom_props_v2", "stream_path": "smpl_custom_01.ymap",
        "field": "entities", "index": 2
      }
    }
  ]
  ```

  It is taken from the source-cache diff documents with the resource overwrites applied, as
  the merge thins them, so an overwrite leaving out the kept item brings the other back.

### Applying Overwrites

```bash
mlo_merger --pipeline -y -i <resources directory> -o <deployed resource> --gamebuild <GetGameBuildNumber()>
```

The pipeline updates the source cache, merges and deploys only what changed. Overwrites are
part of merge freshness, so `-f` is not needed. Use `--merge` alone to update only
`asset/map/merged`. Overwrites that are not applied are listed in the pipeline's
`ignored_overwrites` and in `asset/map/overwrite-cache/warnings.json` (see
[Overwrite Warnings](#overwrite-warnings)); both commands also log each one on stderr as a
warning starting with `Overwrite of`.

#### When Source Or Vanilla Files Change

An overwrite is written against the files its fingerprints name. When the game build moves
the latest vanilla file, or a resource is updated and its overwrite cannot be followed (see
below), the next run (the pipeline updates the source cache first) merges the file again
without the overwrite: the overwrite is left out whole, its document stays as it is, and the
merge succeeds.

When only the resource's file changed, the source cache keeps the version the overwrite was
written against (`asset/map/source-cache/history/{resource}/{stream_path}/{sha256}.*`), and
building the overwrite cache compares that version's diff document with the current one:

- Selectors naming a `target_index` are first pointed at the same item of the current
  version: the modification of the same vanilla item, or the addition equal to the earlier
  one, else of the entity with the same non-zero GUID, else of the one with the same type,
  archetype and LOD level at the same position (within the `ymap` matching tolerance). A
  selector with no single such item is kept as it is.
- If every difference the overwrite left out is still left out by the same selector, or the
  resource no longer makes it, and the selectors leave out nothing new, the overwrite is
  **rewritten in `asset/map/overwrite`** against the current version, without the selectors that
  match nothing any more, and applies again.
- Otherwise, as when an added entity with the same GUID or placed alike, or the change to
  the same vanilla item, differs, it is left as it is and listed in `ignored_overwrites`, to be written again.
- Either way `asset/map/overwrite-cache/source_updates/{resource}/{stream_path}/{sha256}.json`
  (`SourceUpdate`), named after the version it was written against, records it: the
  overwrite as it was (`overwrite`), the differences it left out of that version's diff
  (`reverted`, a diff document's `diffs`), both versions' files relative to the source cache
  (`before`, `after`), the `outcome` (`rewritten` or `manual`), the `reasons` for `manual`,
  and the `rewritten` overwrite. These records are kept; read them to review what was done.
- To see the reverted items in place, read the earlier version with
  `--read --resource {resource} --version {sha256} {stream_path}` (see [`--read`](#--read)).
- A vanilla update is not followed yet.

- A merge that reuses its previous output still checks every overwrite, so
  `ignored_overwrites` lists an outdated overwrite on every run, not only on the run where the
  files changed.
- Write a new overwrite from the current diff document (or, for a vanilla overwrite, the
  current `--read` fingerprint), or remove the entry, to clear it.
- Selectors of an applied overwrite that match no difference are only logged on stderr as
  `Overwrite of ... skips ..., which is not among the differences`; the rest of that
  overwrite still applies.

### Overwrite Warnings

`--generate-overwrite-cache` (and so `--merge` and `--pipeline`) writes
`asset/map/overwrite-cache/warnings.json` (`OverwriteWarnings`): the overwrites that no longer
match the current source and vanilla caches. It is rewritten
whenever the caches or the overwrites change, the merge logs every entry on stderr on each
run, and the pipeline prints the same lists (see [Pipeline Output](#pipeline-output)).

```json
{
  "ignored_overwrites": [
    { "resource": "resource_a", "file": "hei_ch1_11.ymap", "reason": "source_changed" },
    { "file": "0000-base/ymap/hei_ch1_12.ymap", "reason": "vanilla_changed" }
  ]
}
```

| List | Entry | Clear it by |
|---|---|---|
| `ignored_overwrites` | An overwrite not applied after a source or vanilla update; see [the reasons](#pipeline-output) | Rewriting the overwrite from the current diff document, or removing it |

### Pipeline Output

The pipeline prints one line of `PipelineReport`: the files its cached stages added, modified
or removed (`PipelineChanges`), and the [overwrite warnings](#overwrite-warnings):

```json
{
  "vanilla_cache": { "added": [], "modified": [], "removed": [] },
  "source_cache": {
    "added": [],
    "modified": ["asset/map/source-cache/resources/sample_resource_a/hei_ch1_11.ymap"],
    "removed": []
  },
  "merged": { "added": [], "modified": ["asset/map/merged/ymap/hei_ch1_11.ymap"], "removed": [] },
  "ignored_overwrites": [
    { "resource": "sample_resource_a", "file": "hei_ch1_11.ymap", "reason": "source_changed" },
    { "file": "0000-base/ymap/hei_ch1_12.ymap", "reason": "vanilla_changed" }
  ]
}
```

- Each path is placed below the directory the pipeline used for that store (`--vanilla-cache`,
  `--source-cache`, `--merged`), so with the defaults it is relative to the working directory.
- `vanilla_cache` lists the latest vanilla stream files, placed below the vanilla archive
  (`--vanilla`) since the vanilla cache names them there; a file a newer stage replaces is
  listed as removed and the newer stage's file as added. `source_cache` lists the stream files
  moved into the cache, and `merged` the merged stream files.
- Only content changes count: a forced rebuild that writes the same bytes lists nothing, and a
  run that changes nothing prints empty lists.
- `ignored_overwrites` is the current state, not a change, as `warnings.json` records it.
- `ignored_overwrites` lists every overwrite that does
  not apply to the current files, on every run. An entry with `resource` is the resource
  overwrite `resources/{resource}/{file}.diff.json`; one without is the vanilla overwrite
  `vanilla/{file}.diff.json`, `file` being the path it names in the vanilla archive such as
  `0000-base/ymap/{file_name}` (never an `update_rpf/{build}` path: see
  [Vanilla Overwrite Documents](#vanilla-overwrite-documents)). Both names are lowercase; documents are matched
  case-insensitively. `reason` is one of:

  | `reason` | Meaning |
  |---|---|
  | `unsupported_format` | `file` is of a format overwrites do not support yet (only YMAPs are supported) |
  | `source_changed` | The source stream file differs from `target` |
  | `vanilla_changed` | The latest vanilla file differs from `base` (the source, if any, is unchanged), or a vanilla overwrite names another version of the file than the latest. For a vanilla overwrite of a file the title update's patch of its pack replaces, the latest file is the patch's version for the game build: one whose `base` is the pack's own copy, or another build's patch, is reported here |
  | `missing_source` | The resource merges no stream file at `file`, for example after it was removed or excluded |
  | `missing_vanilla` | No latest vanilla file has the file name of `file` |
- Deployment's counts are logged on stderr.

## Example: From Player Position To Overwrite

This example finds the YMAPs around the player, converts them to JSON, renders their
differences in NUI, and writes the differences the user rejects as an overwrite.

```mermaid
sequenceDiagram
    participant C as client / NUI
    participant S as server
    participant M as mlo_merger
    S->>M: -y -i ... -o ... --gamebuild {build} (pipeline, writes the indexes)
    S->>S: load the changed RTreeIndex files
    C->>S: player position
    S->>S: YMAP names whose bounds contain it
    S->>M: --read {name} (per YMAP)
    M-->>S: ReadResult
    S->>S: read YmapReadDocument and YmapComparisonDiff
    S-->>C: models and diffs
    C->>C: render in NUI, choose differences to skip
    C->>S: resource, stream_path, fingerprints, skip, GetGameBuildNumber()
    S->>S: write overwrite/resources/{resource}/{stream_path}.diff.json
    S->>M: -y -i ... -o ... --gamebuild {build} (pipeline)
```

### Shared Message Types

```typescript
// shared/types.ts
import type { OverwriteFingerprint, Ymap, YmapComparisonDiff, YmapDiffSkip } from "./gen_mlo_merger";

/** One source YMAP sent to NUI. */
export interface InspectedFile {
  name: string;
  resource: string;
  streamPath: string;
  /** The source model; `target_index` points into its arrays. */
  model: Ymap;
  /** The latest vanilla model; `base_index` points into its arrays. */
  vanilla: Ymap | null;
  diff: YmapComparisonDiff | null;
}

/** Differences of one source YMAP to leave out of the merge. */
export interface SkipRequest {
  resource: string;
  streamPath: string;
  target: OverwriteFingerprint;
  base: OverwriteFingerprint;
  skip: YmapDiffSkip;
}
```

### 1. Client: Send The Position

```typescript
// client/main.ts
import type { InspectedFile, SkipRequest } from "../shared/types";

RegisterCommand("mloinspect", () => {
  const [x, y, z] = GetEntityCoords(PlayerPedId(), false);
  emitNet("mlo:inspect", x, y, z);
}, false);

onNet("mlo:files", (files: InspectedFile[]) => {
  SetNuiFocus(true, true);
  SendNUIMessage({ type: "files", files });
});

RegisterNuiCallbackType("skip");
on("__cfx_nui:skip", (request: SkipRequest, cb: (result: unknown) => void) => {
  emitNet("mlo:skip", request, GetGameBuildNumber());
  cb({});
});
```

### 2. Server: Find And Convert The YMAPs

```typescript
// server/inspect.ts
import { existsSync, readFileSync, statSync } from "fs";
import { join, resolve } from "path";
import type { ReadResult, RTreeIndex, Ymap, YmapComparisonDiff, YmapReadDocument } from "../shared/gen_mlo_merger";
import type { InspectedFile } from "../shared/types";
import { MERGER_CWD, runMerger } from "./merger";

const readJson = <T>(path: string): T => JSON.parse(readFileSync(resolve(MERGER_CWD, path), "utf8"));

const stores = { merged: "asset/map/merged", source: "asset/map/source-cache", vanilla: "asset/map/vanilla-cache" };
type Store = keyof typeof stores;
const indexes: Partial<Record<Store, { modified: number; index: RTreeIndex }>> = {};

/** Reloads the bounds indexes that changed; call after each pipeline run. */
export function refreshIndex(): void {
  for (const store of Object.keys(stores) as Store[]) {
    const path = resolve(MERGER_CWD, stores[store], "stream_file_rtree.json");
    if (!existsSync(path)) continue;
    const modified = statSync(path).mtimeMs;
    if (indexes[store]?.modified !== modified) {
      indexes[store] = { modified, index: JSON.parse(readFileSync(path, "utf8")) };
    }
  }
}

/** Names of YMAPs whose bounds contain the position. Use RBush for large indexes. */
function ymapsAt(x: number, y: number, z: number): string[] {
  const items = Object.values(indexes).flatMap((loaded) => loaded.index.ymap);
  const hits = items.filter((item) =>
    item.minX <= x && x <= item.maxX && item.minY <= y && y <= item.maxY && item.minZ <= z && z <= item.maxZ
  );
  return [...new Set(hits.map((item) => item.name))];
}

async function inspect(x: number, y: number, z: number): Promise<InspectedFile[]> {
  if (!indexes.vanilla) refreshIndex();
  const files: InspectedFile[] = [];
  for (const name of ymapsAt(x, y, z)) {
    const { stdout } = await runMerger(["--read", name]);
    const result: ReadResult = JSON.parse(stdout.trim().split("\n").pop()!);
    const vanillaFile = result.files.find((file) => "Vanilla" in file.origin);
    const vanilla: Ymap | null = vanillaFile ? readJson<YmapReadDocument>(vanillaFile.output).model : null;
    for (const file of result.files) {
      if (!("Resource" in file.origin)) continue;
      const { resource, stream_path } = file.origin.Resource;
      const diffPath = join("asset/map/source-cache/diff", resource, `${stream_path}.diff.json`);
      files.push({
        name,
        resource,
        streamPath: stream_path,
        model: readJson<YmapReadDocument>(file.output).model,
        vanilla,
        diff: existsSync(resolve(MERGER_CWD, diffPath)) ? readJson<YmapComparisonDiff>(diffPath) : null,
      });
    }
  }
  return files;
}

onNet("mlo:inspect", async (x: number, y: number, z: number) => {
  const player = source;
  try {
    emitNet("mlo:files", player, await inspect(x, y, z));
  } catch (error) {
    console.error(`mlo_merger failed: ${(error as Error).message}`);
  }
});
```

Models can be large. To send less to NUI, send only the arrays you render, such as `entities`.

### 3. NUI: Render And Choose Differences

```typescript
// nui/main.ts
import type { YmapEntity, YmapEntityDiff, YmapDiffSkip } from "../shared/gen_mlo_merger";
import type { InspectedFile, SkipRequest } from "../shared/types";

/** The entity a difference describes: added, removed from vanilla, or modified in the source. */
function entityOf(file: InspectedFile, change: YmapEntityDiff): YmapEntity | undefined {
  if ("Added" in change) return change.Added.entity;
  if ("Removed" in change) return file.vanilla?.entities[change.Removed.base_index];
  return file.model.entities[change.Modified.target_index];
}

/** A selector leaving out one entity difference as a whole. */
function entitySelector(change: YmapEntityDiff): YmapDiffSkip {
  if ("Added" in change) return { entities: [{ Added: { target_index: change.Added.target_index } }] };
  if ("Removed" in change) return { entities: [{ Removed: { base_index: change.Removed.base_index } }] };
  return { entities: [{ Modified: { base_index: change.Modified.base_index } }] };
}

window.addEventListener("message", ({ data }: MessageEvent<{ type: string; files: InspectedFile[] }>) => {
  if (data.type !== "files") return;
  for (const file of data.files) {
    if (!file.diff) continue; // no diff document: cannot be overwritten
    for (const change of file.diff.diffs.entities ?? []) {
      // Show archetype_name, position and the change; call skip() when the user rejects it.
      renderRow(file, change, entityOf(file, change), () => skip(file, entitySelector(change)));
    }
  }
});

function skip(file: InspectedFile, selector: YmapDiffSkip): void {
  const { target, base } = file.diff!;
  const request: SkipRequest = {
    resource: file.resource,
    streamPath: file.streamPath,
    target: { sha256: target.sha256, size: target.size },
    base: { sha256: base.sha256, size: base.size },
    skip: selector,
  };
  fetch(`https://${GetParentResourceName()}/skip`, { method: "POST", body: JSON.stringify(request) });
}

declare function renderRow(
  file: InspectedFile, change: YmapEntityDiff, entity: YmapEntity | undefined, onSkip: () => void,
): void;
declare function GetParentResourceName(): string;
```

Entity positions (`YmapEntity.position`) can also be marked in game, for example with `DrawMarker`.

### 4. Server: Write The Overwrite And Apply It

```typescript
// server/skip.ts
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "fs";
import { basename, dirname, resolve } from "path";
import type {
  PipelineReport, StoreChanges, StreamFileOverwrite, YmapDiffSkip,
} from "../shared/gen_mlo_merger";
import type { SkipRequest } from "../shared/types";
import { refreshIndex } from "./inspect";
import { gameBuildArgs, MERGER_CWD, runMerger } from "./merger";

const RESOURCES_DIR = "C:/fxserver/resources";
const DEPLOY_DIR = "C:/fxserver/resources/[local]/mlo_merged";

onNet("mlo:skip", async (request: SkipRequest, gameBuild: number) => {
  const path = resolve(
    MERGER_CWD, "asset/map/overwrite/resources", request.resource, `${request.streamPath}.diff.json`,
  );
  const current: StreamFileOverwrite | undefined = existsSync(path)
    ? JSON.parse(readFileSync(path, "utf8"))
    : undefined;

  // Keep earlier selectors only while they were written against the same files.
  const sameFiles =
    current?.target?.sha256 === request.target.sha256 && current?.base?.sha256 === request.base.sha256;
  const previous: Exclude<YmapDiffSkip, true> =
    sameFiles && current?.skip && current.skip !== true ? current.skip : {};
  const entities = [
    ...(previous.entities === true ? [] : previous.entities ?? []),
    ...(request.skip !== true && request.skip.entities !== true ? request.skip.entities ?? [] : []),
  ];
  const overwrite: StreamFileOverwrite = {
    schema_version: 2,
    target: request.target,
    base: request.base,
    skip: { ...previous, entities },
  };

  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, JSON.stringify(overwrite, null, 2));

  const { stdout } = await runMerger([
    "--pipeline", "-y", "-i", RESOURCES_DIR, "-o", DEPLOY_DIR, ...gameBuildArgs(gameBuild),
  ]);
  const report: PipelineReport = JSON.parse(stdout);
  for (const ignored of report.ignored_overwrites) {
    console.warn(`Overwrite not applied (${ignored.reason}): ${ignored.resource ?? "vanilla"} ${ignored.file}`);
  }
  const changed = (store: StoreChanges) =>
    store.added.length + store.modified.length + store.removed.length > 0;
  const stores = [report.vanilla_cache, report.source_cache, report.merged];
  if (!stores.some(changed)) return; // nothing to reload
  await refreshIndex();
  ExecuteCommand("refresh");
  ExecuteCommand(`ensure ${basename(DEPLOY_DIR)}`);
});
```

- Source-cache generation moves vanilla-named YMAPs out of each resource's `stream`
  directory, so running the pipeline changes resources under `RESOURCES_DIR` while the
  server is running.
- Clients may need to reconnect before they load the updated stream files.
