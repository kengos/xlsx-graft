# SDK Policy (`sdk/`)

> **Audience: contributors** (human or AI) adding or changing a language SDK.

Every SDK is a thin binding over the engine: it calls the shared C library
(`engine/capi`, header `engine/capi/include/xlsx_graft.h`) and never
reimplements what the engine does. A capability that is missing is missing in
the engine and gets added there. A language with no FFI it can count on runs
the engine another way: JavaScript loads a Node.js addon, and PHP and Go run
the engine's CLI (`engine/cli`, binary `xlsx-graft`) as a subprocess
([Running the CLI](#running-the-cli)).

`sdk/ruby` is the first SDK and the reference: where this page leaves a shape
open, a later SDK reads what Ruby did rather than deciding again.

## Supported language versions

The policy, which outlives any version number: **support every upstream
release line that is not end-of-life, except those whose upstream support ends
within six months.** A floor that reaches end-of-life soon after a release
helps nobody. Re-derive the numbers below when adding an SDK and at each
release.

| Language | Floor | Latest stable | Note |
| --- | --- | --- | --- |
| Ruby | 3.4 | 4.0 | 3.3 reaches end-of-life 2027-03 |
| Python | 3.11 | 3.15 | 3.10 reached end-of-life 2026-10-01 |
| .NET | 10.0 | 10.0 | 8.0 and 9.0 reach end of support 2026-11-10; 11.0 is added once it ships |
| Java | 8 | 25 | LTS lines only; 27 (non-LTS) ends 2027-03. Temurin supports 11 and 17 to at least 2027-10: unless that moves, they leave from 2027-04 while 8 stays, so Java's lines need not be consecutive |
| JavaScript (Node.js) | 24 | 26 | 22 reaches end-of-life 2027-04-30, within six months from 2026-10-30, as this SDK lands; 27 is added once it is Current (2027-04-22) |
| PHP | 8.3 | 8.5 | 8.2 reaches end-of-life 2026-12-31, within six months; 8.6 is added once it ships (2026-11-19). 8.3 leaves from 2027-07, six months before its end-of-life (2027-12-31) |
| Go | 1.26 | 1.27 | Go supports its two latest lines, so the older is always within six months of its end: both are supported. 1.28 (about 2027-02) is added, and 1.26 leaves, when it ships |

**Every supported line is gated, and the required check covers them all.** A
package that only works on the newest interpreter has not supported the
version it claims, and a floor that is only checked on the side stays red
until somebody looks. So `make verify`, and CI's required `make verify` check,
run each SDK on every supported line: the floor and the latest in this table,
and every line between them (Python's 3.12 to 3.14, Java's 11, 17 and 21,
PHP's 8.4).
A non-LTS Java line is supported for six months, so it is always within six
months of its end, and the policy leaves Java with its LTS lines alone.
Node.js ships one line a year from 27 on, every one of them becoming LTS, so
its odd lines end with 25 and each new line is added once it is Current. Go
supports its two latest lines, and a line ships every six months, so the
older is always within six months of its end: the policy would always leave
Go with its newest line alone, and both of Go's lines are supported instead.
The price is time: each line is a run of its own. While iterating,
`LATEST=1` narrows a gate to the latest stable line, and `<LANG>_VER=<line>`
(`RUBY_VER`, `PYTHON_VER`, `DOTNET_VER`, `JVM_VER`, `JS_VER`, `PHP_VER`,
`GO_VER`) to one line.
CI never sets `LATEST`: it runs one job per line, each with
`<LANG>_VER=<line>`.

The lines are listed in the language's `mk/sdk/<lang>.mk` (`<LANG>_LINES`:
`RUBY_LINES` in `mk/sdk/ruby.mk`, `PYTHON_LINES` in `mk/sdk/python.mk`,
`DOTNET_LINES` in `mk/sdk/dotnet.mk`, `JVM_LINES` in `mk/sdk/jvm.mk`,
`JS_LINES` in `mk/sdk/js.mk`, `PHP_LINES` in `mk/sdk/php.mk`, `GO_LINES` in
`mk/sdk/go.mk`, the floor first and the latest last), the one
list the gates and CI read: CI reads it through `make ci:matrix` and runs one
job per line.
Each line is pinned there to a patch release, so a commit gates on the same
interpreter every day. The pin (`<LANG>_PATCH_<line>`) is the release of the
tool that decides what the line's gate checks: the interpreter for Ruby and
Python, the SDK for .NET (an SDK release, not a runtime one), whose release
names the image and carries `dotnet format` and the analyzers, and for Java
the Temurin release of the JDK the line's tests run on (as Docker Hub tags it,
`_` where the version has `+`), for JavaScript the Node.js release, for PHP
the PHP release, and for Go the Go release.
Java's tools (Gradle, javac, javadoc, the formatter) run on one JDK for every
line, pinned in `sdk/jvm/Dockerfile` with Gradle, and compile for the floor
(`--release 8`). (The base image's OS
layers still move when the registry rebuilds the tag.)

## The gate, per language

Every SDK has the same four targets, named job first and language last, and
`sdk:verify` / `sdk:test` / `sdk:lint` run the job for every language. A
language's are defined in `mk/sdk/<lang>.mk`, the every-language ones in
`mk/sdk.mk`:

| Target | What it does |
| --- | --- |
| `sdk:verify:<lang>` | the whole bar: lint, the tests at 100% line coverage, then the package built, installed into a directory of its own and loaded from there |
| `sdk:test:<lang>` | the tests at 100% line coverage |
| `sdk:lint:<lang>` | the linter and formatter checks; needs no engine build |
| `sdk:lock:<lang>` | re-resolve the lockfile after a manifest edit, on the floor, so it never picks a dependency the floor cannot install (each later line's gate checks that line). Writes the file and prints its raw output, like `engine:lock` |

The first three are gates like the engine's: one PASS/FAIL line, the full log
in `.make-logs/`, `V=1` for the raw output. They run the supported lines one
after another and stop at the first red one; `LATEST=1` and `<LANG>_VER=<line>`
narrow them.

- **Everything runs in Docker.** Nobody needs the language installed. The
  image is built from `sdk/<lang>/Dockerfile` on every gate, with `sdk/<lang>`
  as the build context, and is never published: it holds the interpreter and
  the locked dependencies only, and Docker's layer cache keeps a rebuild to a
  no-op until the lockfile changes. Its tag carries a hash of the files it is
  built from, so two working trees gating at once never share one image.
- **The lockfile is committed** and the image installs from it without
  re-resolving it, as every engine gate is `--locked`. Without it the
  linter's version would move between two runs of the same commit. The
  lockfile covers the platforms of CI and of an Apple Silicon Mac's Docker
  (x86-64 and arm64 Linux): Ruby's `Gemfile.lock` names them
  (`sdk:lock:ruby` adds them), and Python's `uv.lock` is universal, every
  platform in one file, as is a NuGet `packages.lock.json` that names no
  runtime identifier (.NET's, one per project), and Gradle's lockfiles,
  since JVM dependencies do not vary by platform (Java's `gradle.lockfile`,
  and `buildscript-gradle.lockfile` for the plugins), and JavaScript's
  `pnpm-lock.yaml`, which carries every platform's optional binaries. The
  formatter Spotless fetches is no configuration Gradle can lock, so its
  version is written in `build.gradle.kts`, and the gate runs `--offline` on
  what the image resolved. PHP's `composer.lock` holds no platform-specific
  package, and is resolved for the floor whichever PHP runs the resolve
  (`config.platform.php` in `composer.json`). Go's SDK requires nothing, and
  its tools are a module of their own, `sdk/go/tools`, pinned by the `tool`
  directive of its `go.mod` and locked by its `go.sum`, which holds every
  platform's hashes: kept out of the SDK's `go.mod`, they never reach a
  user's module graph.
- **The engine library is never built in a language image.**
  `make engine:capi-lib` builds the release library once, for the Docker host's
  architecture, into the gitignored `dist/capi/local/`. The gate mounts the
  repository at `/repo` and points `XLSX_GRAFT_LIBRARY` at it; it is not copied
  into the image, so changing the engine never rebuilds one. JavaScript's
  engine is the Node.js addon instead (below): `make engine:napi` builds it
  the same way into `dist/napi/local/xlsx_graft.node`, and the gate points
  `XLSX_GRAFT_ADDON` at it. The engine of PHP and Go is the CLI (below):
  `make engine:cli-bin` builds it the same way into `dist/cli/local/xlsx-graft`,
  and the gate points `XLSX_GRAFT_CLI` at it.
- **The image's libc must be at least as new as the library's.** The library is
  built on bookworm (glibc 2.36). glibc loads a library built against the same
  or an older glibc; a musl base (alpine) loads nothing. So the base image need
  not be Debian: Microsoft ships no Debian image of .NET 10, and .NET's is
  Ubuntu noble (glibc 2.39), as Java's is (Temurin's noble images; its alpine
  ones are musl). The Node.js addon and the CLI are built on bookworm as well
  (a binary linked against glibc runs on the same or a newer one, as a
  library loads), and JavaScript's image is node's bookworm one, PHP's is
  php's and Go's is golang's.
- **The README's examples of writing are run.** `sdk:verify:<lang>` of an SDK
  that writes runs the code blocks of its README's § Writing a workbook that are
  marked with its language (`ruby`, `python`, `csharp`, `java`, `js`, `php`)
  against the installed package, in a temporary directory, and fails unless each
  one saves its workbook with no diagnostics (the block of Java, of JavaScript
  and of PHP that shows a refused row: unless the engine refuses that row and
  writes no file). Java's check also compares some of the values in
  the workbooks the examples write, and JavaScript's and PHP's every row of them
  and what the examples print. Ruby, Python, JavaScript and PHP read the blocks
  from the README, and fail when the section has a code block marked any other
  way (JavaScript: other than `js` or `text`; PHP: other than `php` or `text`);
  .NET and Java, which compile the blocks, hold a copy in `ReadmeWriting.cs` and
  `ReadmeWriting.java`, and a test fails when the copy and the README differ.
  Java's test fails for a code block marked any other way than `java` or `text`
  too. Go's blocks are compared, by a test, with `readme_examples_test.go`, which
  the SDK's tests run (not the check of the installed module, which writes a
  workbook of its own); the test fails for a code block marked any other way than
  `go`. An SDK that gains writing either runs the blocks read from its README, or
  runs a copy that a test compares with the README.

A language's make file, `mk/sdk/<lang>.mk`, is included by the `Makefile`
after `mk/sdk.mk`. It sets its values under fixed names (`<LANG>_LINES`,
`<LANG>_PATCH_<line>`, the `<LANG>_VER` knob and `<LANG>_IMAGE_INPUTS`;
`mk/sdk.mk`'s header shows Ruby's) and hands them to `sdk_lang`, which defines
from them what every language shares: the lines a gate runs, one make per
line, the CI jobs, the refusal of a line not in the list, the image's tag and
the `docker run` the recipes run in. That `docker run` points
`XLSX_GRAFT_LIBRARY` at the C ABI's library; a language that reaches the
engine otherwise (the Node.js addon, the CLI) sets `<LANG>_ENGINE`, the
`NAME=path` passed to `docker run -e` instead (one without `=`, or one from
the command line or an `override`, stops make; one from the environment is
not read). The file itself writes only what is the language's own: the image
build, the four targets above and their recipes.

A language joins the gates by its name in `SDK_LANGS` (`mk/sdk.mk`), which
makes its private `_sdk-verify-<lang>` a member of `_sdk-verify`, and so of
`_verify` in the `Makefile`: `make verify` runs each `sdk:verify:<lang>` on
every line. CI runs the same thing in parallel: `make ci:matrix` lists one job
per line (`make sdk:verify:ruby RUBY_VER=3.4`, …) from each language's
`CI_JOBS_<lang>`, which `sdk_lang` defines, and refuses a language without
one. The required `make verify` job passes only when every one of them does.
Each SDK keeps its own engine build cache, which its lines share
(`.github/actions/engine-cache`).

## Finding the engine library

An SDK loads the first of:

1. the path in the `XLSX_GRAFT_LIBRARY` environment variable (an empty value
   counts as unset)
2. the path the caller passed
3. the copy shipped inside the package, where each language's package puts it
   ([Platform packages](#platform-packages-release))

The environment comes first because where the engine lives is the deployment's
decision, and it has to be able to override application code. **Nothing
downloads anything**, at install time or at run time.

When none is found, or the file does not load, the SDK raises (as
[Running the CLI](#running-the-cli) defines it) with the three ways above
spelled out. That is a setup mistake rather than a failed call.

The library's file name is `libxlsx_graft_capi.so` / `.dylib`, and
`xlsx_graft_capi.dll` on Windows (no `lib` prefix).

JavaScript is the exception. Node.js has no FFI on the lines it supports, so
the JS SDK loads a Node.js addon, `xlsx_graft.node` (`engine/napi`), which
links the C ABI in statically: one file carrying the whole engine, never the
library above. It looks the addon up in the same order, from
`XLSX_GRAFT_ADDON`, so one environment can point the other SDKs at the
library and JavaScript at the addon.

An SDK that runs the CLI looks it up in the same order too, from its own
variable, so the library, the addon and the CLI can each be pointed at
apart:

1. the path in `XLSX_GRAFT_CLI` (an empty value counts as unset)
2. the path the caller passed
3. `xlsx-graft` on `PATH` (`xlsx-graft.exe` too, on every system, for
   Windows), searched by the SDK itself, so a CLI that is not there is
   reported as missing rather than as a failed run. It stands where the
   packaged copy stands above, until a package ships the CLI. Go skips a
   `PATH` entry that is not absolute, such as `.`, as its `os/exec` refuses
   to run what is found there, and on Windows takes the `.exe` alone.

When a path is set but cannot be run, the SDK raises, as it does for a
library that does not load, rather than falling through to the next way. It
raises too when none is found. A name with no directory in it, set in 1
or 2, is looked up on `PATH` by the system rather than by the SDK.

## Platform packages (`release:*`)

A release ships the engine inside each package, so installing a package needs
no engine of its own. Nothing downloads anything, at install time or at run
time ([Finding the engine library](#finding-the-engine-library)); the packages
carry it. `scripts/release/platforms.tsv` is the one list of platforms the
packages are built for (every other file reads it): Linux x64 and arm64 on
glibc 2.36 or newer, macOS arm64 and x64, and Windows x64, each built **natively
on its own runner** (never cross-compiled). Alpine (musl) and Windows arm64 are
not built; they are added when somebody asks.

| Target | What it does |
| --- | --- |
| `release:matrix` | the platforms and their runners as JSON, for the workflow's matrix |
| `release:native` | the engine of the Docker host's platform (the C ABI library, the Node.js addon and the CLI) into `dist/release/native/<slug>/`, in the toolchain image |
| `release:assemble` | the packages into `dist/release/packages/`, then what each holds, then the host's platform loaded |

They are not members of `make verify`: five platforms are built on five
runners, which a contributor's machine is not. `RELEASE_PLATFORMS=<slug>...`
narrows `release:assemble` to those platforms. `release-artifacts.yml`
(`.github/workflows/`) runs all of it, started by hand and never by a pull
request: Linux in the toolchain image, macOS and Windows with rustup at the
Makefile's `RUST_VERSION` (`scripts/release/build-native.sh`, since their
toolchains do not run in a Linux container), and the packages from the
artifacts of all five. It uploads artifacts and publishes nothing.

| Package | Holds | For |
| --- | --- | --- |
| gem `xlsx_graft-<v>-<platform>.gem` | the library in `lib/xlsx_graft/native/` | a platform of the table (RubyGems picks it; `-gnu` for glibc Linux) |
| gem `xlsx_graft-<v>.gem` | no engine | every other platform: loading it raises the error that names `XLSX_GRAFT_LIBRARY` |
| wheel `xlsx_graft-<v>-py3-none-<tag>.whl` | the library in `xlsx_graft/native/` | a platform of the table (`manylinux_2_36`: built on bookworm's glibc 2.36; `macosx_11_0`) |
| wheel `xlsx_graft-<v>-py3-none-any.whl` | no engine | every other platform, as the gem |
| nupkg `XlsxGraft.<v>.nupkg` | the library of every platform, in `runtimes/<rid>/native/` | every platform of the table: NuGet copies the one that fits into the output of a build, and the SDK looks there and beside the application |
| jar `xlsx-graft-<v>.jar` | no engine | the classes, with no engine |
| jar `xlsx-graft-<v>-<os>-<arch>.jar` (a classifier) | the library in `native/<os>-<arch>/` | one jar a platform, named as JNA names the platform (`linux-x86-64`, `darwin-aarch64`): a project depends on the classifier jars it runs on, and several can share a classpath |
| npm `xlsx-graft` | no engine | the classes; names the platform packages as `optionalDependencies` at its own version (written into the package at the release, not in the checkout) |
| npm `@xlsx-graft/<os>-<cpu>[-gnu\|-msvc]` | the addon `xlsx_graft.node` | one package a platform, selected by `os`, `cpu` and `libc` so npm installs only the one that fits; the JS SDK resolves it from `@xlsx-graft/<…>/xlsx_graft.node` |
| CLI archive `xlsx-graft-<v>-<slug>.tar.gz` (`.zip` on Windows) | the CLI | the PHP and Go SDKs, and anyone running the CLI: `XLSX_GRAFT_CLI` or `PATH` |

The PHP and Go packages carry no engine (they run the CLI), so each holds the
license files and no `THIRD-PARTY-LICENSES`: the Composer archive takes them
from the repository's root when it is built, and the Go module holds copies of
them, since the proxy zips the module's directory alone and refuses links
(`sdk:verify:go` checks they equal the repository's).

Every package holds `LICENSE-APACHE`, `LICENSE-BSD`, `LICENSE-MIT` and
`NOTICE`. A package with the engine in it also holds `THIRD-PARTY-LICENSES`:
the dependencies' code is compiled into the engine, and the licenses ask for
their text to travel with it. A package with no engine has none of their code,
so has no such file. `scripts/release/check_packages.py` checks both ways for
the packages a release assembles, by the names of the files in each package
(the engine at the exact path each SDK looks it up at, and the optional
dependencies of the npm package of the classes), and that no package is there
that nobody asked for.

Each package is built on the floor line of its language and the packages of
the host's platform are loaded on the latest line, with `XLSX_GRAFT_LIBRARY`
(`XLSX_GRAFT_ADDON` for JavaScript) unset, so the only engine they can reach is
the one they carry. A platform the Docker
host cannot load (a Mac's Docker is arm64 Linux) is built and checked by file
names alone, and the run says the load was skipped.

### Dry run

`make release:dry-run` is a member of `make verify` (and of CI's matrix): it
checks that what a release would publish passes its registry's own package
checks and holds the license files, so a pull request that breaks it fails
there, not at the release. It uses no token
and publishes nothing; the network is read to fetch dependencies only. It runs
`version:check` (the crates' path dependencies and the Ruby, Python, .NET,
Java and JS manifests carry the workspace's version, the `[workspace.package]`
version in `engine/Cargo.toml`) and a target per
registry, `release:dry-run:<registry>`:

| Target | What it checks |
| --- | --- |
| `crates` | `cargo publish --dry-run` of the CLI, MCP and engine crates (`xlsx-graft-capi`, `xlsx-graft-napi` and `xlsx-graft-fixtures-gen` say `publish = false`; the first two ship in the SDK packages), then the .crate files by `check_packages.py --crates` |
| `rubygems` | each gem passes `Gem::Specification#validate` strictly, with the project's licenses and the version |
| `pypi` | `twine check --strict` of the wheels |
| `nuget` | the nuspec names the id, version, authors, description, the license as an SPDX expression, the repository and a readme that is in the package |
| `maven` | the Maven Central bundle: the jar, sources, javadoc, the host's classifier jar and the POM, each with `.asc`, `.md5` and `.sha1` (signed with a key generated for the run and deleted when the container exits); the POM's licenses, developers and `scm` |
| `npm` | `npm publish --dry-run` of each package, which prints no warning, and a scoped package says `publishConfig.access` is public |
| `packagist` | `composer validate --strict` and the archive of `sdk/php` |
| `go` | the zip `golang.org/x/mod/zip` (the proxy's code) makes of `sdk/go` |
| `workflow` | `publish.yml` starts only by hand, every job that publishes runs in the `release` environment and runs only the steps and the scripts `check-publish-workflow.rb` lists, the jobs that build or run a fetched tool hold no credential, no job names a secret or an OIDC permission it does not need, and every action is pinned to a commit |

The registries of the packages that hold the engine check the packages of the
Docker host's platform, which `release:native` and `release:assemble` build
first. The packages of the other platforms differ from the host's only in the
engine file; `check_packages.py` checks the names of the engine files in the
release workflow. The source
packages (.crate, the Composer archive, the Go zip) hold the license files and
no `THIRD-PARTY-LICENSES`. Packagist reads the `composer.json` at the root of a
repository, so `sdk/php` is split into a repository of its own at a release,
and holds copies of the license files, as `sdk/go` does
(`scripts/check-license-copies.sh`). The versions stay `0.0.0` until the
release raises them.

## Calling the C ABI

In JavaScript the addon's Rust calls the C ABI (`engine/napi/src/call.rs`) and
hands over the status and, on `XLSX_GRAFT_OK`, an owned copy of the value; the
JS SDK maps the status to a result as below.

- **Declare every function with its types.** An FFI's default return type is
  usually a C `int`, which cuts a returned pointer in half.
- **Copy out exactly the returned length.** Strings cross as a pointer plus a
  length and are not NUL-terminated (rule 1 of the header). Never read one as a
  C string.
- **A call returns a result, not an exception**: whether it worked, the value
  when it did, and diagnostics either way. A status other than `XLSX_GRAFT_OK`
  becomes a failed result carrying one diagnostic, and the out-parameters are
  not read. The diagnostic codes name the status codes for now (`null_arg`,
  `panic`, `unknown_status`); the engine's own diagnostics replace them.

### Reading rows through the C ABI

The header gives the whole contract; this is the shape an SDK builds on.

- **A book, then rows.** `xlsx_graft_book_open_path` / `_open_bytes` make a
  book handle, `xlsx_graft_rows_open` (by index) /
  `xlsx_graft_rows_open_name` (by name, letter case aside) a rows handle
  for one sheet, and `xlsx_graft_rows_next` reads a row a call until it
  writes row number 0 (an empty row has its number and no values). Each
  handle has its close, which an SDK calls however its caller's block
  ends. Closing the book closes the rows of every rows handle opened
  from it, and the file: such a handle answers
  `XLSX_GRAFT_ERR_CLOSED`, and only its own close, which frees what is
  left of it, is still to call. So an SDK need not track its rows
  handles to close the file; it closes the book. The other way round, an
  SDK's rows object holds its book object, so that a garbage collector
  does not finalize the book, and with it the rows, while they are read. The diagnostics are the
  book's, so read them before closing it.
- **Null a handle as you close it.** Using a closed handle is undefined
  behaviour, but a null one is refused with `XLSX_GRAFT_ERR_NULL_ARG` and
  closing it does nothing.
- **One thread at a time** for a book and its rows together, closes
  included: they share state the library does not lock. A finalizer that
  runs on a thread of its own closes only under the program's lock for
  that book, or not at all. After `XLSX_GRAFT_ERR_PANIC` the book and
  its rows answer every call but their closes with it, touching nothing:
  close them, and read no diagnostics. A close that returns it has
  closed its handle all the same.
- **An empty input may be null.** A null pointer with a length of 0 is
  read as no bytes, so an empty array an FFI passes as null needs no
  special case. A path that is not UTF-8 is refused; read that file and
  open its bytes.
- **A cell** is an `XlsxGraftValue`: its `kind` is one of the nine types
  of `read`'s JSON Lines ([below](#reading-rows-read)), in the same order,
  and its fields carry the same value (an elapsed time in milliseconds, a
  date or time in parts). Copy what you keep before the next call: the
  values, and the text they point at, live until then.
- **What is a result.** Opening returns `XLSX_GRAFT_OK` for any file the
  engine could read, a workbook or not; the book's diagnostics
  (`xlsx_graft_book_diagnostics`, read after the rows) say what it found:
  `{"has_errors": B, "error": E, "diagnostics": [...]}`, as `read`'s end
  line says them. `error` is the book's first failure,
  `{"code", "message", "detail"}` in `read`'s words, or null: a sheet refused (an unreadable workbook
  from the open on), or `io` when the host failed while reading rows. A
  refused sheet stays the error when another is read after, so an SDK
  looks a sheet up in the list rather than by trying to open it. A read that a problem in the sheet stopped has no `error`, and an
  error diagnostic. A status refusing a sheet maps to the code `read`
  puts in its end line's `error`, the one the JSON then holds:

  | Status | `error.code` |
  | --- | --- |
  | `XLSX_GRAFT_ERR_WORKBOOK_UNREADABLE` | `workbook_unreadable` |
  | `XLSX_GRAFT_ERR_SHEET_NOT_FOUND` | `sheet_not_found` |
  | `XLSX_GRAFT_ERR_SHEET_AMBIGUOUS` | `sheet_ambiguous` |
  | `XLSX_GRAFT_ERR_SHEET_NOT_WORKSHEET` | `sheet_not_worksheet` |
  | `XLSX_GRAFT_ERR_SHEET_UNREADABLE` | `sheet_unreadable` |

  `XLSX_GRAFT_ERR_IO` is the host failing (the file would not open or
  read, a temporary file would not write), as `read`'s exit 1 without an
  end line is; `xlsx_graft_error_message` says why, on the thread that
  made the call, and `xlsx_graft_error_detail` has the whole of it when the
  message is cut (no bytes otherwise; see
  [The `detail` of an error](#the-detail-of-an-error)). Read both before
  anything that could block: a JVM virtual thread that blocks (on a `java.util.concurrent` lock since Java 21, on a
  monitor since Java 24) may come back on another operating system thread.

### Verifying through the C ABI

`xlsx_graft_verify_path` and `xlsx_graft_verify_bytes` verify a workbook and
write a verify handle holding the result as JSON; `xlsx_graft_policy_check`
checks a policy alone and writes the same kind of handle;
`xlsx_graft_verify_result` lends the JSON and `xlsx_graft_verify_close` frees
the handle. The Node.js addon's `verifyPath(path, options)`,
`verifyBytes(buffer, options)` and `checkPolicy(policy)` make, copy and close
the handle inside the call, and return `{status, value}` with the result's
JSON as `value`.

- **One function: call, copy the result, close, parse.** An SDK does all four
  in one function, closing on every path (`ensure`, `try`/`finally`, `defer`),
  and never makes the verify handle an object of its own: no finalizer, no
  field. The handle holds nothing but the JSON, so an SDK has no reason to
  keep it after copying the result. Copy the result out before the close; parse after.
- **`options` is one JSON object**, `{"policy": {...}, "rules": {...}}`, the
  keys in camelCase, each optional or null for the defaults. An SDK that is
  given a policy when it is built keeps it and writes it into `options` on
  every call (the engine keeps no state). The result is the same object every
  host returns: `{ok, failOn, counts, error, diagnostics}`.
- **Statuses are few.** `XLSX_GRAFT_OK` is returned whenever the engine tried
  to verify. A file that cannot be opened or read is `OK` too, with the
  result's `error` (`{"code": "io", "message": ..., "detail": ...}`) and
  `ok: false`, and so
  is a fault of the policy or the rules, which is a diagnostic
  (`policy_invalid`, `rules_invalid`, `target_invalid`) with the workbook not
  opened. `xlsx_graft_error_message` and `xlsx_graft_error_detail` are not
  used. `XLSX_GRAFT_ERR_INVALID_ARG`
  is a fault of the code that built the call, so an SDK raises it as a bug of
  its own: a path that is not UTF-8 (read that file and verify its bytes), or
  `options` that is not a JSON object of `policy` and `rules` only or is
  larger than 2 MiB. A policy and rules that are each within 1 MiB can add up
  to more, so an SDK checks the size of the options it builds and reports a
  larger one as its caller's fault, not as its own bug.
  `XLSX_GRAFT_ERR_NULL_ARG` and `XLSX_GRAFT_ERR_PANIC` are as for every call;
  after `PANIC` no handle was written.
- **`verify_bytes` does not copy its input.** The bytes are read during the
  call only. Pass memory that stays alive and does not move or change until
  the call returns, which a garbage-collected language does by pinning the
  buffer for the call (or copying it, if the FFI cannot). A buffer over memory
  that another thread may write (a `SharedArrayBuffer`) must not be written
  during the call.
- **Calls may overlap.** The verify entry points keep no shared state, so
  any thread may make any number at once, and a verify handle does not change
  once made, so its result may be read from any thread until the close. The
  close is called once, and not while another call on the handle runs.
- **A policy given when an SDK is built is checked then**: the SDK's verifier
  constructor (for example Ruby's `Verifier.new(policy:)`) calls `xlsx_graft_policy_check` and raises when the
  result is not `ok`, with its `policy_invalid` diagnostics. PHP and Go run
  the CLI, so they do not check on build: a fault of the policy shows up as
  `policy_invalid` diagnostics in the result of the first verify.

### Writing through the C ABI

`xlsx_graft_write_path` and `xlsx_graft_write_bytes` start a write session and
write a write handle (`XlsxGraftWrite`); `xlsx_graft_write_send` gives it the
ops (NDJSON, one JSON object a line, `create` or `open` first and `save` last)
in chunks; `xlsx_graft_write_finish` ends the ops and waits for the session;
`xlsx_graft_write_result` lends the result's JSON,
`xlsx_graft_write_workbook` the workbook of a session in memory, and
`xlsx_graft_write_close` frees the handle. The Node.js addon's `Write`
(`Write.path(input, output, options)` and `Write.bytes(buffer, options)`) has
the getters `status`, `message` and `detail` of the start, `send(chunk)`, which
returns the C ABI's status as a number, `finish()`, which finishes the session, copies
out and closes the handle and returns
`{status, message, detail, result, workbook}`,
and `close()`.

- **The order of calls:** make the handle (a path or bytes), `send` each chunk
  of the ops, `finish`, read the `result` (and the `workbook` of a session in
  memory), copy what you keep, then `close`. A handle is an object of its own
  here, unlike a verify or view handle, because the ops arrive over many
  calls; an SDK closes it on every path (`ensure`, `try`/`finally`, `defer`).
- **A send returns when the session has applied every line the chunk ends,
  or has stopped.** A chunk may end inside a line: the rest of the line is the
  start of the next chunk. The memory a send needs is the line being read and
  the chunk. A `len` of 0 does nothing while the session takes ops.
- **`XLSX_GRAFT_ERR_WRITE_ENDED` is not a failure.** A session stops at its
  first op that is not valid or is refused, at a line after `save` and at a
  failure of the host. The send whose chunk holds the line that stopped it
  returns `WRITE_ENDED`, and so does every later send (a `len` of 0 too). In
  the send that stopped it, the lines of the chunk before that line have been
  applied and the rest of the chunk is discarded; in every later send the
  whole chunk is discarded. The SDK stops sending, calls `finish`
  and reads the result, which holds the cause; it can be read without a
  `finish` too. A policy that is not valid gives a handle already stopped: the
  start returns `OK`, the first send returns `WRITE_ENDED`, and the result
  holds the `policy_invalid` diagnostics.
- **`finish` verifies and saves.** Inside the call, the session writes the
  workbook to a temporary file next to the output (a session in memory: to
  memory, or to a temporary file when the workbook is large) and verifies it.
  Only when the result is `ok` does it replace the output file, or keep the
  bytes that `workbook` returns. So the call can take as long as the workbook
  is large. Sending the `save` op does not save by itself. A handle closed before `finish` ends the session
  without saving: no file is written and no workbook returned. A `finish` on a
  handle that has stopped, or was finished, returns `OK` and changes nothing.
- **`result` and `workbook` return `XLSX_GRAFT_ERR_WRITE_PENDING` while the
  handle takes ops.** `workbook` is NULL with a length of 0 for a session
  that is not `ok` or writes a file. What they lend lives until the close;
  copy it out before.
- **`write_bytes` copies its input**, so the buffer may be freed once the
  call returns; an input given by a path is read by the session.
- **One call at a time.** Never call on a write handle from two threads at
  once; the handle may move between threads when the SDK's own lock orders
  the calls.
- **Making a handle that takes ops starts a thread of the library's** (a handle
  made already stopped by a policy that is not valid starts none), which runs the
  session. When it cannot be started the call returns `XLSX_GRAFT_ERR_IO` and
  writes no handle; `xlsx_graft_error_message` and `xlsx_graft_error_detail`
  say why, on the thread that made the call. No other call starts a thread.
- **A panic of the session's thread** makes the next `send` or `finish` return
  `XLSX_GRAFT_ERR_PANIC`, and then every call on the handle but its close
  does; the close frees the handle all the same.
- **After a fork**, a child process must not call anything on a handle made
  before the fork: the session's thread does not exist in the child.
- **Large parts of a workbook are kept in temporary files** in the operating
  system's temporary folder; a session that writes a file also makes a
  temporary file next to the output before it replaces the output.

### Viewing through the C ABI

`xlsx_graft_tree_path` and `xlsx_graft_tree_bytes` show the parts of a
workbook and the relationships between them (the JSON of `tree`, see
[Listing parts](#listing-parts-tree)); `xlsx_graft_describe_sheet_path` and
`xlsx_graft_describe_sheet_bytes` show the cells of one sheet (the JSON of
`describe-sheet`, see [Describing a sheet](#describing-a-sheet-describe-sheet)).
Each writes a view handle (`XlsxGraftView`) holding the result as JSON;
`xlsx_graft_view_result` lends the JSON and `xlsx_graft_view_close` frees the
handle. The Node.js addon's `treePath(path, options)`,
`treeBytes(buffer, options)`, `describeSheetPath(path, options)` and
`describeSheetBytes(buffer, options)` make, copy and close the handle inside
the call, take `options` as JSON text (a string: JS `null` is not accepted,
the text `null` is), and return `{status, value, message, detail}` with the
result's JSON as `value`. `message` is the reason on `XLSX_GRAFT_ERR_REQUEST_INVALID`,
and absent on every other status of these four functions; `detail` is always
absent, as such a message is whole.

- **One function: call, copy the result, close, parse**, as for a verify
  handle. The view handle holds nothing but the JSON, so an SDK never makes
  it an object of its own.
- **`options` is one JSON object** of at most 2 MiB; empty, only white space,
  or `null` is `{}`. A tree takes no key. The keys of `describe_sheet`, in
  camelCase, each optional, are:
  - `sheet`: a sheet name (a string); not together with `sheetIndex`.
  - `sheetIndex`: the sheet's index in the workbook's list (an integer from
    0). Without `sheet` and `sheetIndex` the first sheet is shown.
  - `range`: an A1 range such as `A1:H50`. The cells shown start at its top
    left cell (at A1 without `range`), are at most `maxRows` rows and
    `maxColumns` columns, and never go past the range.
  - `maxRows`: 1 to 10000 (100 without it).
  - `maxColumns`: 1 to 1000 (30 without it).

  The limits a workbook is read under are the CLI's defaults; the C ABI takes
  no policy.
- **Statuses: which fault returns which status.** A call checks, in this
  order, the pointers, the path, the options as a whole, the values of the
  keys the view takes, and then the workbook, and returns the first fault it
  finds; `*out_view` is written only on `XLSX_GRAFT_OK`.
  - `XLSX_GRAFT_ERR_INVALID_ARG` is only for a path that is not UTF-8 or
    options that are not a JSON object the engine reads (at most 2 MiB;
    empty, only white space or `null` is `{}`; a string with an unpaired
    surrogate escape such as `"\ud800"` and a number beyond a double's range
    such as `1e400` are not JSON to the engine) whose keys are all keys of
    the view. It is a fault of the code that built the call, which an SDK
    raises as a bug of its own (for a path that is not UTF-8, read that file
    and pass its bytes to the `_bytes` function). No message is written for
    `xlsx_graft_error_message` (one of an earlier call may remain), so the
    SDK does not read it.
  - `XLSX_GRAFT_ERR_REQUEST_INVALID` (11, `describe_sheet` only) is every
    fault of the value of a key the view takes. The SDK reads
    `xlsx_graft_error_message` right away on the same thread, before
    anything that could block or move to another thread (as for `IO`), and
    raises the language's argument error with that message. The message is
    English and may change, so an SDK's tests do not compare it across SDKs.
  - `XLSX_GRAFT_OK` is returned otherwise: a file that cannot be opened or
    read (`error.code` `io`), a sheet that is not found (`sheet_not_found`)
    and a workbook with errors are the result's `error` or `ok: false`, not a
    status, and no message is written.

  | # | Fault (`describe_sheet`) | Status | Message |
  | --- | --- | --- | --- |
  | 1 | a pointer that must not be null is (a null path, data or options of length 0 is read as empty) | `NULL_ARG` | no |
  | 2 | the path is not UTF-8 (`_path` functions) | `INVALID_ARG` | no |
  | 3 | the options are larger than 2 MiB | `INVALID_ARG` | no |
  | 4 | the options are not JSON the engine reads (not UTF-8, a syntax error, an unpaired surrogate escape, a number beyond a double's range) | `INVALID_ARG` | no |
  | 5 | the options are neither an object nor `null` (`[]`, `1`, `"x"`) | `INVALID_ARG` | no |
  | 6 | a key the view does not take, `path` included | `INVALID_ARG` | no |
  | 7 | `sheet` is not a string (`null` too) | `REQUEST_INVALID` | yes |
  | 8 | `sheetIndex` is not a JSON integer from 0 to the platform's `usize` maximum (`null`, `5.0`, `-1`, `"1"`, a larger number) | `REQUEST_INVALID` | yes |
  | 9 | `sheet` and `sheetIndex` together | `REQUEST_INVALID` | yes |
  | 10 | `range` is not a string | `REQUEST_INVALID` | yes |
  | 11 | `maxRows` or `maxColumns` is not a JSON integer from 0 to 2^64 - 1, in that order | `REQUEST_INVALID` | yes |
  | 12 | `range` is not an A1 range | `REQUEST_INVALID` | yes |
  | 13 | `maxRows` is outside 1 to 10000, then `maxColumns` outside 1 to 1000 | `REQUEST_INVALID` | yes |
  | 14 | the workbook cannot be opened or read, the sheet is not found or cannot be chosen, or the workbook has errors | `OK`, in the result | no |

  The rows are in the order the faults are found. A tree has rows 1 to 6 and
  14 only (it takes no key, so any key is row 6). A key whose value is `null`
  is not absent but row 7, 8, 10 or 11, so an SDK sends only the keys it was
  given. **SDK duty:** when its caller gives a string that is not well-formed
  Unicode (in JS, `String.prototype.isWellFormed()` is false) or an integer
  beyond a double's range, the SDK raises its own argument error without
  calling; any other fault of the options is an SDK bug. The statuses
  `NULL_ARG` and `PANIC` are as for every call; after `PANIC` no handle was
  written. `xlsx_graft_view_result` returns `OK`, `NULL_ARG` when `view`,
  `out_ptr` or `out_len` is null, and `PANIC`; `xlsx_graft_view_close`
  returns `OK` (a null handle does nothing) or `PANIC`.
- **The `_bytes` functions do not copy their input**, as `verify_bytes` does
  not: the bytes are read during the call only, and must stay alive and
  unchanged until it returns.
- **Calls may overlap.** The view entry points keep no shared state, so any
  thread may make any number at once, and a view handle does not change once
  made, so its result may be read from any thread until the close. The close
  is called once, and not while another call on the handle runs.
- **How large a result is.** Every output that grows with the workbook is
  bounded: the JSON of a view is some 15 MB at most without its diagnostics,
  and some 25 MB with the diagnostics of the default policy.

## Running the CLI

An SDK that runs the engine's CLI (PHP, Go) treats a run the way the others
treat a call into the C ABI: it returns a result, and *raises* only for a
setup mistake, or for a sheet request the CLI refuses (`describe-sheet`'s
exit 2, [Views in an SDK](#views-in-an-sdk)). Here and in
[Finding the engine library](#finding-the-engine-library), *raises* means the
language's own way of reporting one: an exception where the language has them
(Ruby, Python, PHP, …), an `error` returned beside the result where it does
not (Go). It is never a result.

- **No shell.** The CLI is started from an array of arguments (`proc_open`
  with an array in PHP, `exec.Command` in Go), and never through a shell.
  On POSIX each argument reaches the CLI as it is, and is never a command.
  Windows has no argument array: the runtime quotes them into one command
  line by the C runtime's rules, and the CLI's runtime splits it again, so
  the CLI is an `.exe`; a `.bat` or `.cmd` would hand that line to `cmd.exe`,
  which reads it by rules of its own. (Go's `os/exec` would try `PATHEXT`'s
  extensions, `.cmd` among them, for a name with none, so on Windows the Go
  SDK adds `.exe` to a set path or name that has no extension.)
- **stdin reads its end at once** (closed, or the null device), so a CLI
  that ever asked for input does not wait. The exception is
  [`write`](#writing-write), which reads the ops from its stdin. stdout and
  stderr are read apart: stdout is what the call returns, stderr only ever
  explains a failure. Neither is left to fill a pipe while the other is read
  (PHP sends stderr to a temporary file, and stdout too for every command but
  `read`, and reads them once the CLI has ended; Go's `os/exec` reads both at
  once), or while the ops are written to stdin.
- **A run asks for JSON** (`--format json`) and reads exactly one JSON object
  from stdout. `--version --format json` prints `{"version":"0.0.0"}`.
- **What is a result.** A run that started and ended:

  | The run | The result |
  | --- | --- |
  | exit 0, stdout a JSON object with what the call reads (`version` a string) | successful, with the value |
  | exit other than 0, or killed by a signal (but [`sheets`](#listing-sheets-sheets)' exit 1 with its object, [`read`](#reading-rows-read)'s with its end line and [`verify`](#verifying-verify)'s and [`write`](#writing-write)'s 1 or 2 with their object, and [`tree`](#listing-parts-tree)'s and [`describe-sheet`](#describing-a-sheet-describe-sheet)'s 1 with its object; `describe-sheet`'s 2 is an argument error, which PHP throws and Go returns), or an end that could not be read (in PHP, only when stdout does not hold the whole result; below) | failed, diagnostic `exit_status`: the status, the signal or that the end could not be read, and the start of stderr |
  | exit 0, stdout not JSON, not an object, or without what the call reads | failed, diagnostic `invalid_output`: the start of stdout, if any |

  A diagnostic's message quotes the output as
  [Text a message quotes](#text-a-message-quotes) says. The `detail` of an
  `exit_status` has all of stderr when the message says less, and an
  `invalid_output` has none
  ([The `detail` of an error](#the-detail-of-an-error)). The codes are
  provisional, as the status codes are: the engine's own diagnostics replace
  them once the CLI reports some.
- **What raises.** A run that never started:

  | The cause | The message |
  | --- | --- |
  | no CLI found, or the one found cannot be started | why, then the three ways of [Finding the engine library](#finding-the-engine-library) |
  | the language cannot start a process at all (PHP: `proc_open` disabled, or no temporary file for stderr or stdout) | what is missing, and not the three ways: another CLI would not start either |

  A run that started raises only when `describe-sheet` exits with 2, a sheet
  request the CLI refuses (the message is the CLI's stderr without its
  `xlsx-graft: ` prefix), in a write of PHP for an exception of `build`, an
  `InvalidArgumentException` and a `ClosedException` ([Writing in an
  SDK](#writing-in-an-sdk)), in a read of PHP for a `ClosedException` in a
  forked process (below), and, in Go, when the caller's `ctx` ends it
  (below) and, in a write, for an error of `build` or of an op ([Writing in an
  SDK](#writing-in-an-sdk)).

- **The handlers of the application (PHP).** Neither the error handler nor a
  signal handler of the application runs in the middle of a step of the SDK
  (writing a temporary file, starting the CLI, reading its output, removing
  its files). The SDK sets the error handler aside for the step, so a handler
  that throws for each warning gets none of a failure the SDK handles itself.
  Where `pcntl_async_signals` is on, it turns it off for the step and calls
  `pcntl_signal_dispatch()` where the step waits for the CLI to end, about
  every millisecond, and after the step. What a signal handler throws while a
  call waits is thrown by the call, the same instance, once the SDK has killed
  the CLI (a command that reads leaves nothing half done) and removed its
  temporary files. [`write`](#writing-in-an-sdk) differs: its CLI is never
  killed, and a session that an exception interrupts saves nothing. The limits
  of this for the commands that read:
  - While `rows()` waits for the next line of the CLI, a signal handler runs
    when the line has come or the CLI's output has ended.
  - When a signal handler calls `exit()` while the SDK waits for the CLI, the
    CLI is left to end by itself, and the temporary files of the call stay.
  - When a signal handler throws as `open` or `openBytes` starts to close the
    book, and throws again for another signal as the SDK starts the close
    again, the CLI is left to end by itself, and the temporary file of
    `openBytes` stays.
  - When a signal handler calls `pcntl_async_signals(true)` while the SDK waits
    for the CLI, and the handlers of the next two signals throw at once, the
    CLI and the temporary files may stay.
  - Where `proc_terminate` is disabled, the SDK waits for the CLI to end rather
    than kills it. When the CLI is a script that does not `exec` the engine,
    the script is killed and the engine goes on.
- **A forked process (PHP).** Only the process that started a run of the CLI
  uses it: its output, its end, and the kill. Only the process that wrote the
  temporary file of a workbook or a policy removes it. For the commands that
  read, in a process forked from that one ([`write`](#writing-in-an-sdk) refuses
  the whole session there):
  - The next row of a `rows()` whose first row was asked for before the fork
    throws a `ClosedException`. To stop such rows, to return from the callback
    and to call `exit()` leave the run to the process that started it.
  - A call during whose wait for the CLI a signal handler forks throws a
    `ClosedException` in the forked process, once the handler has returned. When
    the handler forks before the CLI is started, or once it has ended, the call
    returns a result in both processes. While `rows()` waits for a row, the
    handler runs once the row has come: the forked process gets that row too,
    and the next one throws.
  - The forked process may call `sheets()` and `rows()` of the book itself,
    which starts a run of its own. The file of `openBytes` is removed when the
    callback of the process that wrote it returns, so that process waits in the
    callback for the one it forked.
  - End the forked process with `exit()`.
  - The SDK tells the processes apart by `getmypid`, so it cannot where that is
    disabled: the forked process then uses the run and removes the files.
  - Where `proc_terminate` is disabled, a process that stops its rows early may
    wait until the process forked from it has ended, which holds the output of
    the CLI open.
- **A signal is not a status.** A CLI killed by one is reported by the
  signal's number, never as if it had exited with it (PHP's `proc_close`
  returns the number as a status, so the SDK reads `proc_get_status`; Go's
  `ExitCode` is -1 for both a signal and a run not ended, so the SDK reads
  the wait status). An end the SDK cannot read at all (Go's, when the
  application ignores SIGCHLD and the system reaps the CLI first) is an
  `exit_status` too, saying why. PHP cannot read the status either when the
  application ignores SIGCHLD or waits for its child processes itself
  (`proc_get_status` gives -1 and no signal). It then reads stdout all the
  same: the engine prints a result after all its work, so stdout that holds
  the whole result of the command is the result, successful or failed, and
  anything else is an `exit_status` that says the status could not be read.
  A value `describe-sheet` refuses is then such an `exit_status` too, with the
  CLI's message, rather than an `InvalidArgumentException`; in an application
  that waits for its child processes itself it can be either, as PHP may read
  the status first.
- **A path is an argument.** The CLI refuses an empty path, and no argument of
  a process can hold a NUL. The SDK checks for both before it runs the CLI:
  the result fails with an `invalid_arg` `error` (`a path must not be
  empty`, `a path must not hold a NUL`), the CLI is not run, and the callback
  or `build` is not called. To an SDK over the C ABI or the addon the empty path
  of a workbook to open is a file that cannot be opened, an `io` error.
- **No timeout of the SDK's own, and no cap on the output.** `--version`
  returns at once and prints one line. A read can take long, and its
  caller stops it by taking no more rows, which closes stdout (below); the
  CLI stops at the next output it flushes, which the SDK waits for (PHP
  kills it instead: nothing of the application runs while a cleanup waits).
  PHP adds no timeout of its own: it is synchronous, waiting on a pipe with
  one would take `stream_select`, which does not wait on a pipe on
  Windows, and `max_execution_time` does not count the time spent waiting
  for the CLI but on Windows. Go takes the caller's `context.Context`
  instead, a deadline or a cancel: once it is done, the CLI running is
  killed at once, and the call returns the context's error, as Go's own
  calls do. A command that reads leaves nothing behind (the engine spools to
  unnamed temporary files, which the system removes however the CLI ends).
  [`write`](#writing-write) killed while it saves leaves the output as it was or
  replaced whole, and the call returns the context's error either way; it may
  also leave a file `.xlsx-graft-*` in the output's folder, where the engine
  writes the workbook before it takes its name. The SDK does not remove
  that file, which may belong to another session; a session in memory leaves
  nothing, as its output is in the temporary folder of the call.
  A CLI started through a script that does not `exec` it is the script
  killed: the SDK then stops reading stdout, or writing the ops of a `write`,
  and lets the engine hold the pipes a second at most. The engine of a
  `write` that was sent its `save` goes on all the same, and may replace the
  output after the call returned, so let the script `exec` the CLI.
  Neither PHP nor Go caps the output: a line is a row, which every SDK
  holds whole, and the engine's limits bound it as they bound the row any
  host gives (Go reads a line whole, rather than through a
  `bufio.Scanner`, whose 64 KiB a row of long strings passes).

### Listing sheets (`sheets`)

`xlsx-graft sheets <path> --format json` prints one JSON object, the
workbook's sheets in the order it lists them; the CLI's `sheets --help`
gives the whole contract. An SDK lists a book's sheets with it, as an SDK
over the C ABI calls `xlsx_graft_book_sheets`.

- **The object** is `{"ok": BOOL, "sheets": [SHEET, ...], "error":
  {"code": "workbook_unreadable", "message": TEXT, "detail": null} | null,
  "diagnostics": [...]}`. A `SHEET` is `{"index": N, "name": NAME, "kind":
  KIND, "state": STATE}`: the index `read --sheet-index` takes, `kind` one
  of `worksheet`, `chartsheet`, `dialogsheet`, `macrosheet` and `unknown`
  (which part the sheet is is not known), `state` one of `visible`,
  `hidden` and `veryHidden`, as the addon names them (the CLI never prints
  the addon's `unknown` state, which only a C ABI newer than the addon
  gives). `sheets` is empty
  when `error` is set. `ok` is as `read`'s: no `error` and no diagnostic
  an error.
- **The diagnostics** are those of opening the workbook, which `read`
  prints too: it opens the workbook the same way.
- **What is a result**: exit 0 or 1 with the object, a result (successful
  when `ok`). Exit 1 with no object is the host failing, and stderr says
  why: `exit_status`, as any other exit or a signal is. Exit 0 with no
  object, or one without `sheets`, is `invalid_output`.

### Reading rows (`read`)

`xlsx-graft read <path> [--sheet <name> | --sheet-index <n>] --format json`
prints JSON Lines: a line per row as the sheet is read, then one end line.
The CLI's `read --help` gives the whole contract; an SDK that reads rows
reads it a line at a time, so it never holds the sheet.

- **A row** is `{"row": 3, "cells": [CELL, ...]}`: its number, from 1, and
  the value of each column from A to its last cell. Only the rows the sheet
  writes come. A `CELL` is `{"type": TYPE, "value": VALUE}`:

  | `type` | `value` |
  | --- | --- |
  | `empty` | `null` |
  | `string` | a string |
  | `number` | a JSON number with a fraction or an exponent (`3.0`, `1e+16`): read it as a float |
  | `boolean` | `true` or `false` |
  | `date` | `"YYYY-MM-DD"` |
  | `time` | `"hh:mm:ss.sss"` |
  | `datetime` | `"YYYY-MM-DDThh:mm:ss.sss"` |
  | `elapsed` | an integer: milliseconds, not wrapped at a day |
  | `error` | the error value as written (`"#N/A"`) |

  A date, time or datetime is the workbook's wall-clock time with no time
  zone, counted in the workbook's date system and rounded to the
  millisecond; giving it a time zone is the SDK's to decide.
- **The end** is the last line, the one without `row`:
  `{"ok": BOOL, "sheet": {"index": N, "name": NAME} | null, "rows": N,
  "error": {"code": CODE, "message": TEXT, "detail": TEXT | null} | null,
  "diagnostics": [...]}`.
  `ok` is false when `error` is set (`workbook_unreadable`,
  `sheet_not_found`, `sheet_ambiguous`, `sheet_not_worksheet`,
  `sheet_unreadable`) or a diagnostic is an error. `sheet` is null only
  when there is no sheet to choose (`workbook_unreadable`,
  `sheet_not_found`, `sheet_ambiguous`). The diagnostics are the engine's
  own, as every host prints them.
- **What is a result**, decided in this order:
  0. the SDK closed stdout itself, its caller having stopped taking rows:
     not a failure, whatever the status and stdout's tail (below);
  1. exit 0 or 1 (or, in PHP, an exit status that could not be read) with
     the end line last: a result (successful when `ok`),
     with the rows that came;
  2. else an exit other than 0, or a signal: `exit_status`, whatever
     stdout holds. Exit 1 with no end line is the host failing (the file
     would not open or read, a temporary file or the output would not
     write), and stderr says why; the last line may be cut off;
  3. exit 0 with a line that is not JSON, or without the end line:
     `invalid_output`.
- **Stopping early.** An SDK whose caller stops taking rows closes the
  CLI's stdout. A CLI still writing stops reading at the next output it
  flushes and exits 0 without a word or the end line; one that had
  written everything already exits as `ok` says. Either way the SDK does
  not read the status as a failure (rule 0). PHP ends the CLI itself after
  closing stdout, rather than wait for its next output.

### Verifying (`verify`)

`xlsx-graft verify <path> --format json` prints one JSON object, the result
of checking the workbook under the host's policy and the caller's rules; the
CLI's `verify --help` gives the whole contract. An SDK over the CLI (PHP, Go)
verifies with it, as an SDK over the C ABI calls `xlsx_graft_verify_path`.

- **The arguments** are `[--policy FILE] [--target ENTRY]... [--best-effort
  ENTRY]... [--allow-function NAME]... [--allow-part KIND]... [--fail-on
  error|warn]`, each repeated as often as there are values. An SDK writes
  each as one argument, `--name=value` (so a value starting with `-` is not
  read as a flag), and the path after `--`. The SDK
  gives the rules it was called with and leaves out the ones it was not
  given; the policy it holds is a file it writes (a temporary one, removed
  after the run) or the path it was given.
- **The object** is `{"ok": BOOL, "failOn": "error"|"warn", "counts":
  {"error": N, "warn": N, "notice": N}, "error": {"code": "io", "message":
  TEXT, "detail": TEXT | null} | null, "diagnostics": [...]}`, the one the C ABI
  returns. `error`
  is only the host failing to read a file (the workbook, or the policy
  file); everything the workbook shows, and every fault of the policy and the
  rules (`policy_invalid`, `rules_invalid`, `target_invalid`), is a
  diagnostic.
- **The exit status** is 0 when `ok`, 1 when not `ok` or when a file could
  not be read, and 2 when the policy or the rules are not valid (or the
  command line is not one clap takes). **Unlike `sheets` and `read`, the
  object is on stdout with exit 0, 1 and 2 alike** (and, once the result is printed, stderr is empty), so
  a failed read of the workbook and a fault of the policy are results, not
  failures of the run. Exit 2 with no object (stdout empty, clap's message
  on stderr) is a command line the SDK built wrong: `exit_status`.
- **What is a result**: exit 0, 1 or 2 with the object, a result
  (successful when `ok`). Exit 0 with no object, or one without `ok`, is
  `invalid_output`. A policy that is not valid is found in the first verify
  (`new` does not check it, unlike the `new` of an SDK over the C ABI, which
  checks it with `xlsx_graft_policy_check`). When the policy file cannot be
  read, the rules are not checked: the object has `error` and no diagnostic.

### Writing (`write`)

`xlsx-graft write [INPUT] --output FILE --format json` runs one write session
over the ops on its standard input and prints one JSON object, the session's
result; the CLI's `write --help` gives the whole contract, which the C ABI
returns too (`xlsx_graft_write_path`). The PHP and Go SDKs write with it.
`write` is the one command that reads its standard input, so it is the
exception to the rule of Running the CLI that stdin reads its end at once: an
SDK that calls it sends the ops there.

- **The arguments** are `[--policy FILE] --output FILE [INPUT]`. Without
  `INPUT` the session creates a workbook and its first op is `create`; with
  it the first op is `open`. An SDK writes each option as one argument,
  `--name=value`, and `INPUT` after `--`. The workbook written replaces the
  file at `--output` only when the session ends `ok`; no file is written
  otherwise.
- **The ops** are NDJSON on the standard input, one JSON object a line, the
  last one `save`. The engine saves when its input ends after the `save`, and
  refuses the session (`line_after_save`) when a line that is not blank follows
  it. The session stops at the first op that is not valid or is
  refused and reads no more, so a program that sends the ops sees a broken
  pipe, which it ignores; the object says why the session stopped.
- **The object** is the `WriteReport` of the C ABI: `{"ok", "failOn",
  "counts", "carriedCounts", "error", "diagnostics", "carriedDiagnostics",
  "stylesPart", "sheets"}`. `error` is only the host failing to read or write
  a file or the standard input (`INPUT`, the policy file, the output or the
  ops on the standard input); every fault of the policy
  (`policy_invalid`), of an op (`op_invalid`, `op_refused`) and of the rules in
  the first op (`rules_invalid`) is a diagnostic. `sheets` and `stylesPart`
  are empty and `null` when the result is not `ok`.
- **The exit status** is 0 when `ok`, 1 when not `ok` (a fault of an op, a
  fault of the rules in the first op, a finding as severe as `failOn`, or a
  file that could not be read or written), and 2 when the policy is not valid
  (no op is read) or the command line is not one clap takes. Unlike
  `verify`, a fault of the rules (`rules_invalid`) is exit 1, because the
  rules are in the ops, not in the command. **The object is on stdout with
  exit 0, 1 and 2 alike, one line however the session ended**, and once it is
  printed stderr is empty. Exit 2 with no object (stdout empty, clap's
  message on stderr) is a command line the SDK built wrong.
- **What is a result**: exit 0, 1 or 2 with the object, a result (successful
  when `ok`). Exit 0 with no object, or one without `ok`, is `invalid_output`.
  PHP and Go read `sheets`, `stylesPart` and `carriedDiagnostics` too, each key
  as the type the contract gives it: an object whose keys are missing or of another
  type is `invalid_output` (exit 0) or `exit_status` (exit 1 or 2), with no
  value.

### Listing parts (`tree`)

`xlsx-graft tree <path> --format json` prints one JSON object, the parts of
the workbook's package and the relationships between them; the CLI's
`tree --help` gives the whole contract, which the C ABI, the SDKs and the MCP
server return too.

- **The arguments** are the path alone, written after `--`.
- **The object** is `{"ok", "error", "diagnostics", "complete",
  "relationshipsKnown", "relationships", "parts"}`. `ok` is true when `error`
  is null and no diagnostic is an error. `error` is null, or `{"code": "io",
  "message": TEXT, "detail": TEXT | null}` when the file cannot be opened, is
  not a regular file, or
  stopped being readable while it was read; what is wrong inside the file
  (not a zip, a part that cannot be read) is a diagnostic. `parts` is empty
  when the package could not be opened (not a zip, say), and when `error` is
  `io`. A name, an id, a type, a content type and an external target are
  quoted from the workbook and tidied for display (control characters,
  bidirectional formatting characters, the line and paragraph separators and
  the tag characters removed, and a value over 200 characters cut, ending in
  `…`), so they are not exact values: they are not for comparing or for
  using again as a path, and no command prints them exactly.
- **The exit status** is 0 when `ok` and 1 when not, a file that cannot be
  opened included. **The object is on stdout with exit 0 and 1 alike** (and
  stderr is empty). Exit 2 has no object (stdout empty, clap's message on
  stderr): a command line the SDK built wrong, `exit_status`.
- **What is a result**: exit 0 or 1 with the object, a result (successful
  when `ok`). Exit 0 with no object, or one without `ok`, is
  `invalid_output`.

### Describing a sheet (`describe-sheet`)

`xlsx-graft describe-sheet <path> --format json` prints one JSON object, the
cells of one sheet within a window; the CLI's `describe-sheet --help` gives
the whole contract, which the C ABI, the SDKs and the MCP server return too.

- **The arguments** are `[--sheet NAME | --sheet-index N] [--range RANGE]
  [--max-rows N] [--max-columns N]`, and the path. Without a sheet, the first
  (index 0) is described, whatever its kind. An SDK writes each as one
  argument, `--name=value`, and the path after `--`.
- **The object** is `{"ok", "error", "diagnostics", "sheet", "dimension",
  "used", "shown", "truncated", "complete", "rows", "merges"}`. `error` is
  null, or `{"code": CODE, "message": TEXT, "detail": TEXT | null}`, CODE one of
  `io` (the file
  cannot be opened, is not a regular file, stopped being readable while it was
  read, or the temporary file for a large shared strings table cannot be
  written), `workbook_unreadable`, `sheet_not_found`, `sheet_ambiguous`,
  `sheet_not_worksheet` and `sheet_unreadable`; `sheet` is null when none was
  chosen, and when the `io` error occurred before a sheet was chosen; `sheet`
  is set when the `io` error occurred while the sheet's rows were read. A
  cell is `{"ref", "type", "value"}`, where `type` and `value` are as `read` gives them, and
  has `"truncated": true` only when its text was cut. The sheet's name,
  `dimension` and the text of a cell are tidied for display (control
  characters other than the tab, the line feed and the carriage return,
  bidirectional formatting characters, the line and paragraph separators and
  the tag characters removed; a cell's text cut at 1,000 characters, and
  `truncated` says so; a name or a dimension cut at 200 characters, ending in
  `…`). The exact text of a cell comes from `read` and the exact name of the
  sheet from `sheets`; no command prints `dimension` exactly.
- **The exit status** is 0 when `ok`, 1 when not (a file that cannot be
  opened, and a sheet that cannot be chosen or read, included), and 2 when
  `--range` is not an A1 range or `--max-rows` or `--max-columns` is out of
  its bounds (or the command line is not one clap takes). **The object is on
  stdout with exit 0 and 1 alike** (and stderr is empty). Exit 2 has no object
  (stdout empty, the reason on stderr): a value the SDK's caller gave that the
  CLI refuses, which PHP throws as an `\InvalidArgumentException` and Go
  returns as an `*InvalidRequestError`, with the reason (see
  [Views in an SDK](#views-in-an-sdk)), not a result.
- **What is a result**: exit 0 or 1 with the object, a result (successful
  when `ok`). Exit 0 with no object, or one without `ok`, is
  `invalid_output`.

## Verifying in an SDK

How an SDK offers `verify`, whichever way it reaches the engine
([the C ABI](#verifying-through-the-c-abi), the addon, or
[`verify`](#verifying-verify)). The Ruby, Python, .NET, Java, JavaScript, PHP
and Go SDKs take the same shape in each language's idiom.

- **A verifier, then calls.** The host's policy goes to the constructor; the
  caller's rules go to each call, in the language's own style:

  | SDK | Constructor | Calls |
  | --- | --- | --- |
  | Ruby | `Verifier.new(policy:)` | `verify(path, ...)`, `verify_bytes(data, ...)` with the keywords `targets`, `best_effort`, `allow_functions`, `allow_parts`, `fail_on` |
  | Python | `Verifier(policy=..., library=...)` | `verify(path, *, targets=...)`, `verify_bytes(data, *, ...)` with the same keyword-only names as Ruby |
  | .NET | `new Verifier(JsonObject? policy, string? library)` | `Verify(path, ...)`, `VerifyBytes(data, ...)` with the named arguments `targets`, `bestEffort`, `allowFunctions`, `allowParts`, `failOn` |
  | Java | `new Verifier(Map policy)`, `new Verifier(Map policy, String library)` | `verify(path, rules)`, `verifyBytes(data, rules)`, where `rules` is a `VerifyRules` (`VerifyRules.none().targets(...).allowParts(...)`; each method returns a new `VerifyRules`) |
  | JavaScript | `new Verifier({ policy, addon })` | `verify(path, { targets, ... })`, `verifyBytes(data, { ... })` with the keys `targets`, `bestEffort`, `allowFunctions`, `allowParts`, `failOn` |
  | PHP | `new Verifier(?array $policy = null, ?string $cli = null)` | `verify($path, ...)`, `verifyBytes($data, ...)` with the named arguments `targets`, `bestEffort`, `allowFunctions`, `allowParts`, `failOn` |
  | Go | `NewVerifier(policy map[string]any, opts ...Option) (*Verifier, error)` | `Verify(ctx, path, rules)`, `VerifyBytes(ctx, data, rules)`, where `rules` is a `VerifyRules` (`Targets`, `BestEffort`, `AllowFunctions`, `AllowParts []string`, `FailOn string`) |

  The SDK writes the engine's names: `bestEffort`, `functions.allow`,
  `parts.allow`, `failOn`, and leaves out a key the caller did not give. It
  does not check their types or values: a fault of the rules is a
  `rules_invalid` or `target_invalid` diagnostic of the result. In JavaScript,
  where the rules are a plain object whose keys nothing else checks at run time,
  the SDK checks the keys before the workbook is opened: a key that is not a
  rule (`target`) and rules that are not a plain object (a `Map`) throw
  `TypeError`, as the `rules` of a `Writer` do. A rule that holds a value JSON
  does not have throws there too, as such a value in the policy does (below); a
  value JSON has is left to the engine, whatever its type, unless the rules are
  nested too deep (below). It checks the options of a constructor
  (`new Verifier({ polcy })`), of `version` and of `XlsxReader` as it checks the
  keys of the rules, before it looks for the addon, and the request of
  `describeSheet`, before the workbook is opened.
- **The policy** is given as the language's map: a Hash (Ruby), a `dict`
  (Python), a `System.Text.Json.Nodes.JsonObject` (.NET), a `Map` (Java), an
  object (JavaScript), an array (PHP) or a `map[string]any` (Go). Ruby, Python
  and PHP take keys in snake_case and write them as camelCase (a key already in
  camelCase stays; values stay as they are; Hashes, dicts or arrays inside
  Arrays or lists too; PHP renames the string keys, leaves the integer ones,
  writes an empty array at the root as `{}`, the object it stands for, and
  refuses two keys of one array that are the same in camelCase). .NET,
  Java, JavaScript and Go do not rename a key: the policy's keys are the
  engine's camelCase names, so the same policy file as the CLI's `--policy`
  works once parsed (in Go, `json.Unmarshal` into a map). In JavaScript a policy
  that is not a plain object (a `Map`, which JSON would write as `{}`, an array,
  a string) throws `TypeError` before the SDK looks for the addon; `null` and
  `undefined` are no policy. A value inside the policy that JSON does not have
  throws there too, with a message that says where it is as a JSON pointer
  (`/policy/maxEntries`): `TypeError` for a function, a symbol, a `BigInt`, an
  instance of a class (a `Map`, a `Date`), a value of `JSON.rawJSON`, an
  `undefined` or a hole in an array and an object that contains itself,
  `RangeError` for NaN and an infinity. A policy or rules nested more than 100
  objects and arrays deep throw `RangeError`. An enumerable key that is a
  symbol, of the policy or of an object inside it, throws `TypeError` too, as it
  does in the options, the rules and a request. An object that inherits an
  enumerable key is not a plain object. An object whose prototype has no
  prototype of its own and no enumerable key is a plain object. The SDK reads
  each value once and writes what it read and checked; it calls no
  `toJSON`, and leaves out a key whose value is `undefined`. An SDK over the C
  ABI or the addon checks the policy in the constructor with
  `xlsx_graft_policy_check` (the addon's `checkPolicy`) and raises when the
  result is not `ok`, whether the engine
  found the policy invalid (`policy_invalid` diagnostics) or the check itself
  failed (`panic`, `null_arg`, `unknown_status`, `diagnostics_unreadable`): Ruby
  `PolicyInvalid`, Python `PolicyInvalidError`, .NET `PolicyInvalidException`,
  Java `PolicyInvalidException`, JavaScript `PolicyInvalidError`. It keeps the
  checked policy as JSON text, so that the caller changing their own map
  afterwards changes nothing. An SDK over the CLI (PHP, Go) does not check it
  ([Verifying (`verify`)](#verifying-verify)): it writes the policy as JSON
  when the verifier is made, which finds a policy that cannot be written as
  JSON and a CLI that cannot be found, and the engine finds a policy it does
  not take at the first `verify`, as `policy_invalid` diagnostics of the
  result. It writes the JSON to a temporary file at each `verify` (PHP:
  `xlsx-graft-<random>/xlsx-graft.json`, a directory made for it that only its
  user may enter; Go: `xlsx-graft-<random>.json`, readable by its user only),
  passes it as `--policy=<file>` and removes it (and in PHP the directory)
  when the run ends, however it ends; a file it cannot write is an `io` error
  of the result and the CLI is not run. PHP's `mkdir` ignores its mode on
  Windows, where the directory takes the access list of PHP's temporary
  directory (`sys_get_temp_dir()`, the user's `%TEMP%` by default).
- **The result is a Result with no value.** It is successful when the
  engine's `ok` is true. The SDK uses the result's `error` only when `ok` is
  false. In JavaScript an `error` that is not null is a failure whatever `ok`
  is. The `error` is `io` when the file cannot be read, and the SDK adds what the
  engine keeps none of (`panic`, `null_arg`, `unknown_status`,
  `diagnostics_unreadable`, and the `io` of a path the SDK could not read,
  below). `diagnostics` are the engine's, as for reading,
  `origin` aside. **`failOn` and `counts` are not in the result**: the counts
  are those of `diagnostics` by severity, and a result whose `failOn` is
  `warn` (the caller's or the policy's) fails on a warning, so it can fail
  with no diagnostic of severity `error`. An SDK over the CLI (PHP, Go) adds
  `exit_status` and `invalid_output` for a run that gave no result,
  `invalid_arg` for an empty path or a NUL, and `io` for a temporary file it
  cannot write.
- **What raises** is a mistake of the caller's: a policy the engine does not
  take (in the constructor of an SDK over the C ABI or the addon), options
  of more than 2 MiB (the policy and the rules written as JSON; an SDK over
  the C ABI or the addon), a value that JSON cannot write, an argument of the
  wrong kind; and `XLSX_GRAFT_ERR_INVALID_ARG`, a bug of the SDK's own. The
  names, per language:

  | SDK | Policy the engine does not take | More than 2 MiB, a value JSON cannot write, an argument of the wrong kind | `INVALID_ARG` (a bug of the SDK) |
  | --- | --- | --- | --- |
  | Ruby | `PolicyInvalid` | `ArgumentError` (a policy that is not a Hash); a path or data of the wrong class raises Ruby's own `TypeError` or `NoMethodError` | `Error` |
  | Python | `PolicyInvalidError` | `ValueError` (more than 2 MiB, NaN or Infinity, text that cannot be encoded as UTF-8: an unpaired surrogate), `TypeError` (a policy that is not a mapping, a value of a type JSON cannot write, a path or data of the wrong kind), `RecursionError` (dicts and lists nested past Python's recursion limit) | `Error` |
  | .NET | `PolicyInvalidException` | `ArgumentException` (more than 2 MiB; a policy `JsonObject` that cannot be written as JSON: NaN, a `Type` value, nesting too deep; the SDK wraps the writer's exception in it) | `XlsxGraftException` |
  | Java | `PolicyInvalidException` | `IllegalArgumentException` (more than 2 MiB, NaN or Infinity, a value of an unknown type, nesting too deep, text that cannot be encoded as UTF-8: an unpaired surrogate); `NullPointerException` for a null `path`, `data` or `rules` | `XlsxGraftException` |
  | JavaScript | `PolicyInvalidError` | `RangeError` (more than 2 MiB, NaN or an infinity, a policy or rules nested more than 100 deep), `TypeError` (a value of a type JSON does not have, such as a function, a `BigInt` or a `Map`, an object that contains itself, or an object with an enumerable key that is a symbol, in the policy or the rules, options, a policy or rules that are not a plain object, a key that is not an option or a rule, an `addon` that is not a string, `data` that is not a `Uint8Array`, a path that is neither a string nor a `file:` URL, a URL that Node.js makes no path of) | `XlsxGraftError` |
  | PHP | — (the policy is not checked by the constructor) | `InvalidArgumentException` (a policy that cannot be written as JSON: INF, NAN, a string that is not UTF-8, nesting too deep; a policy with two keys of one array that are the same in camelCase; an element of `targets`, `bestEffort`, `allowFunctions` or `allowParts` that is not a string) | — (no C ABI) |
  | Go | — (the policy is not checked by `NewVerifier`) | `NewVerifier` returns an error for a policy that cannot be written as JSON (NaN, an infinity, a channel, a function); `Verify` and `VerifyBytes` return the context's error when it ended the run | — (no C ABI) |

  PHP's `CliNotFoundException` and Go's `*CLINotFoundError` are a setup with
  no CLI: no CLI is found when the verifier is made, or it cannot be started
  when a call runs it.

  Each exception for a policy the engine does not take holds `diagnostics`:
  the `error` of the check first if there is one, then the check's
  diagnostics; the message is `the policy is not valid:` followed by each
  message, separated by `; `.

  PHP and Go check only that the path is not empty and that neither it nor a
  rule holds a NUL (below) and, in PHP, that each element of a list is a string:
  a `targets` or `allow` value the engine does not take is a `target_invalid` or
  `rules_invalid` diagnostic (the CLI reads the value it is given as one
  argument, `--target=<value>`, so one that starts with `-` is no flag). A
  `failOn` that is not `error` or `warn`, and a value that is not UTF-8, are
  refused by the CLI's own command line, which prints no result: the call
  fails with `exit_status`, quoting the CLI's message, where an SDK over the C
  ABI says `rules_invalid`. A path that is empty or holds a NUL fails as
  [Running the CLI](#running-the-cli) says, and so does a rule that holds a NUL
  (`invalid_arg`, `an argument must not hold a NUL`). PHP's `failOn: ''`, unlike
  `null`, gives the CLI `--fail-on=`, which it refuses (`exit_status`); Go
  gives no argument for an empty string.

  A string of the policy or the rules that holds a lone surrogate is not an
  error in .NET and JavaScript: the SDK writes U+FFFD in its place, and the
  engine judges the text it gets, as a diagnostic. Go does the same for a
  string of the policy that is not UTF-8 (`json.Marshal` writes U+FFFD).
  Java raises `IllegalArgumentException`, Python raises `ValueError` and PHP
  raises `InvalidArgumentException` for one, before the engine or the CLI is
  called (above).
- **A path that is not UTF-8** is read by the SDK and verified as bytes, so
  the engine never gets it; a file that cannot be read is an `io` error, and
  then the engine does not check the rules (for any other path it does, and a
  fault of the rules is a diagnostic). PHP and Go give the path to the CLI as it
  is, whatever bytes it holds, and the CLI opens it as a path of the operating
  system. What counts as not UTF-8 depends on the
  language: Ruby, a string marked with an encoding other than UTF-8, US-ASCII
  or binary (an SDK does not convert it); Python, a path whose `os.fsencode`
  bytes are not valid UTF-8; .NET, Java and JavaScript, a string with a lone
  surrogate. In JavaScript the SDK reads the file itself, and Node.js opens
  the name with U+FFFD in place of the lone surrogate.
- **How the bytes of `verify_bytes` reach the engine** differs, because the
  engine reads them during the call only and does not copy them:

  | SDK | The input |
  | --- | --- |
  | Ruby, Python | The SDK passes a copy of its own, so the caller changing the buffer during the call changes nothing. |
  | .NET | The span is pinned for the call and read in place. It must not change until the call returns. |
  | Java | JNA passes the array through JNI, which may copy or pin it; the SDK copies nothing, the caller must not change the array until the call returns. |
  | JavaScript | The engine reads the `Uint8Array` in place during the call (JavaScript runs nothing else meanwhile). A `SharedArrayBuffer` that another thread may write is the caller's to keep still. |
  | PHP, Go | The SDK writes the bytes to a temporary file before it runs the CLI, which reads a path: in PHP `xlsx-graft-<random>/xlsx-graft.xlsx`, in a directory made for it that only its user may enter; in Go `xlsx-graft-<random>.xlsx`, readable by its user only. It removes the file (and in PHP the directory) when the run ends. On Windows PHP's `mkdir` ignores its mode, and the directory takes the access list of PHP's temporary directory (`sys_get_temp_dir()`, the user's `%TEMP%` by default). A change to the bytes once the SDK has written the file has no effect. A file the SDK cannot write is an `io` error of the result, and the CLI is not run. |
- **A verifier does not change after it is made**, so threads share one and
  call it at once (Ruby, Python, .NET and Java). In JavaScript a verifier is
  likewise unchanging, but it belongs to the thread that made it: a worker
  thread makes its own. An SDK over the C ABI calls, copies the result out and
  closes within one function ([above](#verifying-through-the-c-abi)); the
  addon does the same inside its call. A Go `*Verifier` is likewise
  unchanging (the CLI's path and the policy's JSON), so goroutines share one
  and call it at once; each call writes temporary files of its own. PHP runs
  one thread and needs no such rule.

## Views in an SDK

How an SDK offers the `tree` and `describe_sheet` views, whichever way it
reaches the engine ([the C ABI](#viewing-through-the-c-abi), the addon, or the
CLI's [`tree`](#listing-parts-tree) and
[`describe-sheet`](#describing-a-sheet-describe-sheet)). Every SDK has them,
in the same shape, in its idiom.

- **A viewer, then calls.** The constructor takes only the engine library
  (in PHP and Go, the CLI, found when the viewer is made, as a verifier's is);
  a view takes no policy (the limits are the CLI's defaults) and gives no text
  form (that is for the CLI and MCP):

  | SDK | Constructor | Calls |
  | --- | --- | --- |
  | Ruby | `Viewer.new(library:)` | `tree(path)`, `tree_bytes(data)`, `describe_sheet(path, sheet:, range:, max_rows:, max_columns:)`, `describe_sheet_bytes(data, ...)` with the same keywords |
  | Python | `Viewer(library=None)`; `library` is keyword-only | `tree(path)`, `tree_bytes(data)`, `describe_sheet(path, *, sheet=None, range=None, max_rows=None, max_columns=None)`, `describe_sheet_bytes(data, *, ...)` with the same keywords |
  | .NET | `new Viewer(string? library = null)` | `Tree(path)`, `TreeBytes(data)`, `DescribeSheet(path, sheet, sheetIndex, range, maxRows, maxColumns)`, `DescribeSheetBytes(data, ...)` with the same arguments |
  | Java | `new Viewer()`, `new Viewer(String library)` | `tree(path)`, `treeBytes(data)`, `describeSheet(path, request)`, `describeSheetBytes(data, request)`, where `request` is a `SheetRequest` (`SheetRequest.first().sheet(...).range(...)`; each method returns a new `SheetRequest`); `describeSheet(path)` and `describeSheetBytes(data)` take no request |
  | JavaScript | `new Viewer({ addon })` | `tree(path)`, `treeBytes(data)`, `describeSheet(path, { sheet, range, maxRows, maxColumns })`, `describeSheetBytes(data, { ... })` with the same keys; each key is optional, and so is the object |
  | PHP | `new Viewer(?string $cli = null)` | `tree($path)`, `treeBytes($data)`, `describeSheet($path, sheet:, range:, maxRows:, maxColumns:)`, `describeSheetBytes($data, ...)` with the same arguments, each optional |
  | Go | `NewViewer(opts ...Option)` | `Tree(ctx, path)`, `TreeBytes(ctx, data)`, `DescribeSheet(ctx, path, request)`, `DescribeSheetBytes(ctx, data, request)`, where `request` is a `SheetRequest` |

- **The keywords are the options' keys.** In Ruby, `sheet:` is the sheet's
  index when it is an Integer (`sheetIndex`) and its name otherwise (`sheet`; a
  Symbol is written as a String); `range:` is `range`, `max_rows:` is `maxRows`
  and `max_columns:` is `maxColumns`. Python's keywords are the same, and its
  `sheet` is the index when it is an `int` that is not a `bool` (a `bool` is
  written as `sheet`, which the engine refuses with `REQUEST_INVALID`). .NET
  has two arguments in place of one: `sheet` (a name) is `sheet` and
  `sheetIndex` (an `int`) is `sheetIndex`, and passing both is
  `REQUEST_INVALID` from the engine. The SDK writes the key of each keyword
  whose value is not the language's null (Ruby nil, Python `None`, .NET
  `null`) and leaves out the others. Java's `SheetRequest` has a method for
  each key: `sheet(String)` is `sheet`, `sheetIndex(Integer)` is `sheetIndex`
  (so a name and an index can both be given, which the engine refuses with
  `REQUEST_INVALID`, as in .NET), `range(String)`, `maxRows(Integer)` and
  `maxColumns(Integer)`; the SDK writes the keys that have a value, in the
  order `sheet`, `sheetIndex`, `range`, `maxRows`, `maxColumns`. In JavaScript
  `sheet` is the index when it is a number (`sheetIndex`) and its name
  otherwise (`sheet`), so a name and an index cannot be given at once;
  `range`, `maxRows` and `maxColumns` are the keys of the same names, and a key
  whose value is `null` or `undefined` is left out. Leaving a keyword out and passing null
  are the same, because the engine takes a key whose value is `null` as
  `XLSX_GRAFT_ERR_REQUEST_INVALID`. PHP and Go pass the options to the CLI as
  its arguments (`--sheet=NAME`, `--sheet-index=N`, `--range=RANGE`,
  `--max-rows=N`, `--max-columns=N`). In PHP `sheet` is `--sheet-index` when
  it is an `int` and `--sheet` when it is a `string`; `range`, `maxRows` and
  `maxColumns` are `--range`, `--max-rows` and `--max-columns`; a null
  argument is left out. Go's `SheetRequest` has a field for each: `Sheet`
  (`--sheet`), `SheetIndex` (an `*int`, `--sheet-index`), `Range`, `MaxRows`
  and `MaxColumns`; a field of its zero value (`""`, nil, 0) is left out, as in
  `VerifyRules`, so `MaxRows: 0` is the CLI's default rather than an error. A
  name and an index given together are refused by the CLI (PHP's one `sheet`
  argument cannot hold both), and Go returns that as an `*InvalidRequestError`
  (below). A `tree` takes no
  options.
- **The types follow one rule.** Each JSON object is a type and each key is an
  attribute of it, named in the language's style (Ruby and Python, snake_case:
  `relationshipsKnown` is `relationships_known`; .NET, PascalCase:
  `RelationshipsKnown`; Java and JavaScript, camelCase as the key is:
  `relationshipsKnown`, an accessor `relationshipsKnown()` in Java and an
  attribute in JavaScript) and otherwise as the key is (`row`, `ref`, `type`).
  The types are `Tree`, `TreePart`, `TreeRelationship`, `TreeTarget` (the
  JSON's `{"part": name}` or `{"external": target}`: the other attribute is
  null), `Grid`, `GridTruncated`, `GridRow` and `GridCell`;
  `Grid`'s `sheet` is the SDK's `SheetInfo`, whose keys it has. A JSON `null`
  is the language's null. A cell with no `truncated` key has `truncated` false.
  A cell's `value` is the JSON's value as it is: a string, a number (a float
  for `number`, an integer of milliseconds for `elapsed`) or a boolean, and a
  string for a date, a time and a date-time. In .NET the value is an
  `object` that is a `string`, a `bool`, a `long` for a JSON number written as
  an integer (an elapsed time's milliseconds) or a `double` for any other
  number, as Python and Ruby read the same JSON (`2.0` is a float, `90000` an
  integer). In Java the value is an `Object` that is a `String`, a
  `Boolean`, a `Long` for a JSON number written as an integer or a `Double` for
  any other number, read as .NET reads it; in JavaScript it is a `string`, a
  `boolean` or a `number`, and `2.0` and `2` are the same number, as JSON.parse
  reads them. A .NET `SheetInfo` has `kind` and `state` as enums, and a string
  newer than the SDK is `Unknown`; a Java `SheetInfo` has them as enums too
  (`SheetKind`, `SheetState`), and a string newer than the SDK is `UNKNOWN`, and
  a JavaScript one is the string `'unknown'`. A .NET `size` and
  `compressedSize` are `ulong`, and its lists are `IReadOnlyList`, which a
  record compares by reference, so compare their items; Java's `size()` and
  `compressedSize()` are `long`, its lists are unmodifiable `List`s, and its
  types have no `equals`, so compare their items too. Ruby and Python use
  frozen arrays and tuples, which compare by their items; JavaScript's types
  and arrays are frozen. In PHP the attributes are named as the keys are
  (`$tree->relationshipsKnown`), a cell's value is a `string`, a `bool`, an
  `int` for a JSON number written as an integer that fits in an `int` or a
  `float` for any other number, as `json_decode` reads them, `SheetInfo`'s `kind` and `state` are
  the enums `SheetKind` and `SheetState` (a string newer than the SDK is
  `Unknown`), and the lists are `list`s. In Go the fields are PascalCase
  (`RelationshipsKnown`, and `ID` for a relationship's `id`), a key that may
  be null is a pointer (`ContentType`, `Referenced`, `Sheet`, `Dimension`,
  `Used`, `Shown`, and a target's `Part` and `External`), `Size` and
  `CompressedSize` are `uint64`, a cell's `Value` is an `any` that is a
  `string`, a `bool`, an `int64` for a JSON number written as an integer that
  fits in an `int64` or a `float64` for any other number, and a `SheetInfo`'s `Kind` and `State` are
  `SheetKindUnknown` and `SheetStateUnknown` for a string newer than the
  SDK. The names, ids and values are made
  for display (control characters removed, a long one cut), so they are not
  exact; to read exact values an SDK reads the rows
  ([Reading rows in an SDK](#reading-rows-in-an-sdk)). A key the SDK does not
  know is ignored. The JSON comes from the engine library the SDK loaded, so
  the SDK reads it by its keys and does not check the type of every value.
  JSON that cannot be parsed, or that lacks a key the SDK reads, makes a
  `diagnostics_unreadable` failure with no value. In JavaScript, so does JSON
  that has a value of another type for a key the SDK reads. PHP and Go read the
  CLI's output, each key as the type the contract gives it: output whose keys
  are missing or of another type is `invalid_output` (exit 0) or `exit_status`
  (exit 1), with no value, as for verify.
- **The result is a Result with a value, also when it fails.** It is
  successful when the engine's `ok` is true; its `error` and `diagnostics`
  are the engine's (`origin` aside). In JavaScript an `error` that is not null
  is a failure whatever `ok` is. Its value is the `Tree` or `Grid` the
  engine made even when `ok` is false: a workbook with errors gives what could
  be read, a sheet that is not found gives a `Grid` whose `sheet` is null, and
  a file that does not exist gives a `Tree` with no parts. The value is null
  only when the SDK failed to get one: `panic`, `null_arg`, `unknown_status`
  (from the status), `diagnostics_unreadable` (JSON it cannot read) and the
  `io` of a path that is not UTF-8 (in JavaScript, not well-formed UTF-16)
  whose file it cannot read. In PHP and Go the value is null (in Go, whose
  value is a `*Tree` or a `*Grid`, a nil pointer) only when the CLI gave no
  view (`exit_status`, `invalid_output`), when the path is empty or the path,
  `sheet` or `range` holds a NUL, which no argument of a process can hold
  (`invalid_arg`, and the CLI is not run), and when the data of a `Bytes` call
  cannot be written to a temporary file (`io`).
- **What raises**, per language:

  | SDK | `XLSX_GRAFT_ERR_REQUEST_INVALID` | Before the call: an integer beyond a double's range, a value JSON cannot write, a string that is not Unicode, options of more than 2 MiB | `INVALID_ARG` (a bug of the SDK) |
  | --- | --- | --- | --- |
  | Ruby | `ArgumentError`, with the engine's message as it is | `ArgumentError` (`10**400`; a String whose bytes are not valid in its encoding, NaN or Infinity, nesting too deep; 2 MiB) | `Error` |
  | Python | `ValueError`, with the engine's message as it is | `ValueError` (`10**400`; NaN or an infinity, a string holding a lone surrogate, a cyclic value; 2 MiB), `TypeError` (a value JSON cannot write), `RecursionError` (dicts and lists nested too deep) | `xlsx_graft.Error` |
  | .NET | `ArgumentException`, with the engine's message as it is | `ArgumentException` (a `sheet` or `range` holding a lone surrogate; 2 MiB; the numeric arguments are `int?`, so none is beyond a double's range) | `XlsxGraftException` |
  | Java | `IllegalArgumentException`, with the engine's message as it is | `IllegalArgumentException` (a `sheet` or `range` holding an unpaired surrogate; 2 MiB; the numeric methods take an `Integer`, so none is beyond a double's range); `NullPointerException` for a null `path`, `data` or `request` | `XlsxGraftException` |
  | JavaScript | `RangeError`, with the engine's message as it is | `RangeError` (a value that is NaN, an infinity or a string holding a lone surrogate, which would name another sheet or range if it were written as U+FFFD; 2 MiB), `TypeError` (options or a request that is not a plain object, a key the options or the request do not have, an `addon` that is not a string, a value of the request that is not a string, a number, a boolean, `null` or `undefined`, `data` that is not a `Uint8Array`, a path that is neither a string nor a `file:` URL, a URL that Node.js makes no path of) | `XlsxGraftError` |
  | PHP | `describe-sheet`'s exit 2: `\InvalidArgumentException`, with the CLI's message | none: the arguments are typed, an empty path or a NUL is an `invalid_arg` result, and a `sheet` or `range` that is not UTF-8 is refused by the CLI with exit 2 | — (no C ABI) |
  | Go | `describe-sheet`'s exit 2: the error `*InvalidRequestError`, its `Message` the CLI's | none: as PHP | — (no C ABI) |

  In PHP and Go the message is the CLI's stderr with its `xlsx-graft: `
  prefix removed (a fixed message of the SDK's when it is empty), so it names
  the CLI's options (`--range "A0" is not a range of cells …`, `--max-rows 0 is not between 1
  and 10000`) rather than the SDK's arguments, and it is always that call's.
  A `tree`'s exit 2 can only be a command line the SDK built wrong, so it is
  an `exit_status` failure. As for verify, PHP also raises
  `CliNotFoundException` and Go returns a `*CLINotFoundError` when the CLI
  cannot be started, and Go returns ctx's error when ctx ended the run; the
  result is then Go's zero `Result`.

  The SDK checks no other type or value of the options: `sheet: 1.5`,
  `range: 3`, `max_rows: 0` and `max_rows: "2"` (in Python `sheet=1.5`,
  `range=3`, `max_rows=0`; in .NET `maxRows: 0`, or `sheet` with
  `sheetIndex`; in Java `maxRows(0)`, or `sheet` with `sheetIndex`; in
  JavaScript `maxRows: 0` or `sheet: 1.5`) are `REQUEST_INVALID` and raise the argument error with the
  engine's message. The SDK reads the message right after the call that
  returned the status, on the same thread (in Ruby, also within the same guard
  against interrupts as the call). Under Ruby's M:N threads a Ruby thread may
  move between the operating system's threads across calls, so in Ruby the
  message may be another call's, which the SDK cannot tell apart and gives as
  it is, or empty, for which the SDK gives a fixed message of its own (as it
  does when `xlsx_graft_error_message` does not return `OK`). A Python or .NET
  thread is an operating system thread, so the message read right after the
  call is that call's; the fixed message is for one that cannot be read. So it
  is in Java, which reads it on the same operating system thread right after
  the call with nothing between that could block (a virtual thread that blocks
  may move to another operating system thread). In JavaScript the addon
  returns the message with the status, so it is always that call's.
- **A path that is not UTF-8, the input of the `_bytes` calls and threads**
  are as for [verify](#verifying-in-an-sdk): the SDK reads the file and sends
  its bytes (an unreadable file is an `io` failure with no value; in PHP and
  Go the CLI opens the path, and a file it cannot open is an `io` failure with
  a `Tree` or `Grid`), the bytes
  are copied for the call (in .NET, the `*Bytes` calls do not copy them: they
  pin the data for the call, as verify does; Java does not copy them either,
  JNA passes the array through JNI, which may copy or pin it, so the array must
  not change until the call returns; JavaScript reads the `Uint8Array` in
  place), and a viewer does not change after it is made, so threads share one
  and call it at once (in Java; a JavaScript worker makes its own viewer, as
  it does a verifier). PHP and Go, which run the CLI, pass a path to it as it
  is (the CLI opens it as the system's path), and write the data of a
  `Bytes` call to a temporary file only the user can read, removed after the
  run, as verify does (changing the data once it is written has no effect); a
  Go viewer may be used by any number of goroutines at once.
- **How large a result is**: the JSON of a view is some 15 MB at most without
  its diagnostics and some 25 MB with the diagnostics of the default policy,
  and the SDK holds the parsed value too.

## Reading rows in an SDK

How an SDK hands a sheet's rows to its caller, whichever way it reaches the
engine ([the C ABI](#reading-rows-through-the-c-abi), the addon, or
[`read`](#reading-rows-read)). Ruby's `XlsxGraft::XlsxReader` set it; a
later SDK takes the same shape in its own language's idiom.

- **A book in a scope.** The caller opens a workbook from a path or from
  bytes and gets a book for the length of a block (a context manager, a
  `using`, a try-with-resources). The book lists its sheets (name, kind and
  state, named as the addon names them: `worksheet`, `chartsheet`,
  `dialogsheet`, `macrosheet`, `unknown`; `visible`, `hidden`,
  `veryHidden`), and picks one by name (letter case aside) or by index
  (from 0, every sheet counted), the first when given neither. Its rows
  come one at a time, each with its number from 1 and its values from
  column A, nothing held but the row given. When the scope ends, however
  it ends, the SDK reads the diagnostics and closes the book, which closes
  its rows; reading from it after raises.
- **Nothing leaves the caller's block early.** A sheet refused reads no
  rows, an unreadable workbook lists no sheets, and a problem in a sheet
  or the host failing ends that sheet's rows; the block goes on, and the
  result says what happened. A panic in the engine ends every sheet of
  the book: no sheet reads a row after it, and the book lists none. An exception the
  caller's block raises is the caller's: it propagates, the book closed
  first, as `File.open`, `with` and `using` do. A setup mistake (no engine
  library, an argument of the wrong kind) raises as
  [Finding the engine library](#finding-the-engine-library) says.
- **The call returns a result.** On success its value is what the
  caller's block returned; a failed result has none, so a caller that
  wants the rows read before a stop keeps them outside the block. Where
  the scope has no value (Python's `with`, .NET's `using`, Java's
  try-with-resources), the book holds the result, read after the scope,
  and its value is none; a file that cannot be opened then still runs the
  block, with no sheets. It is
  successful exactly when `read`'s `ok` would be true: no `error`, and no
  diagnostic of severity `error`. A problem the engine finds in a sheet
  leaves such a diagnostic (the rows before it have come), and where it
  stopped is its `location`; a stop of the SDK's own leaves `error`
  alone, naming the row in its message.
- **`error`** is the first thing that stopped the call short, in the
  engine's words when the engine kept it too. The book's diagnostics JSON
  keeps the engine's: the five codes of `read`'s `error`
  (`workbook_unreadable`, `sheet_not_found`, `sheet_ambiguous`,
  `sheet_not_worksheet`, `sheet_unreadable`, in `read`'s words, naming
  the sheet asked for) and `io`. The SDK adds what the engine keeps none
  of: an open that failed (`io`, with the message of
  `xlsx_graft_error_message` and the detail of `xlsx_graft_error_detail`, or
  those the addon returns), `invalid_arg` (a path or a sheet name that is not
  UTF-8), `panic`,
  `null_arg`, `unknown_status`, `unknown_value` (a value of a kind newer
  than the SDK), `datetime_unrepresentable` (a date-time the caller's
  timezone cannot place, as one its daylight saving skips or has twice),
  `diagnostics_unreadable` (JSON the SDK cannot read) and `interrupted`
  (a close an exception cut short, below). An SDK over the CLI has no
  status to name: it adds `exit_status` and `invalid_output`
  ([Running the CLI](#running-the-cli)) for a run that failed, and
  `invalid_arg` for an empty path, a sheet name that is not UTF-8, or a path
  or name holding a NUL, for which it does not run the CLI. Go's
  `datetime_unrepresentable` is also an elapsed time beyond a `time.Duration`'s
  292 years. A sheet refused stays the error even when another is read after: to
  look for a sheet, look in the list.
- **`diagnostics`** are the engine's, every field of the JSON every host
  prints but `origin` (outside the contract). The SDK adds none to them:
  what it finds is `error`, a diagnostic of severity `error` with no
  `args` or `location`.
- **Values** take the language's own types where it has one:

  | Cell | Ruby | A language with wall-clock types |
  | --- | --- | --- |
  | empty | `nil` | its null |
  | string | `String` | its string |
  | number | `Float`, `3.0` included | its double |
  | boolean | `true` / `false` | its boolean |
  | date | `Date` | its date |
  | time | `XlsxGraft::TimeOfDay` (hour, minute, second, millisecond) | its time of day |
  | datetime | `Time` in `timezone:`, UTC by default | its date-time with no zone |
  | elapsed | `Float` of seconds | its duration, else seconds |
  | error | `XlsxGraft::CellError` (the text, `"#N/A"`) | a type of the SDK's |

  A date-time is the workbook's wall-clock time with no zone. A language
  whose date-time type carries one (Ruby's `Time`, JavaScript's `Date`,
  Go's `time.Time`, PHP's `DateTimeImmutable`) takes the zone from the
  caller, UTC unless told; one with a type that carries none (Python's
  naive `datetime`, Java's `LocalDateTime`, .NET's `DateTime` of
  `Kind = Unspecified`) returns that. A time of day keeps its parts when
  the language has no type for one, rather than becoming a date-time on a
  date the workbook never gave, or seconds an elapsed time would be
  mistaken for; so does a date alone (JavaScript's `CalendarDate` and
  `TimeOfDay`, `Date` being an instant). An elapsed time where the
  language has no duration is seconds, or milliseconds where the
  language counts time in them (JavaScript). An error value is never a
  string, which a cell holding the text `#N/A` would be too.
- **What an SDK over the CLI keeps.** Every list of the sheets is a run of
  `sheets` and every sheet's rows a run of `read`, each opening the file
  again, so a file changed in between is read as it is then. Each run
  reports the problems of opening the workbook again, by the same JSON: the
  SDK keeps a diagnostic as many times as one run gave it, and not again
  for a later run that gives it as often. It lists the sheets once and
  keeps the list. It keeps the runs open, to stop them when the book
  closes, and no diagnostics of a run it stopped, the CLI printing none.
  The path is the CLI's to open, so a file that cannot be opened still
  runs the block, its first run failing with `exit_status` (quoting why; the
  reason comes after the path, so with a long path it is in `detail` alone),
  as a book that holds the result does; a path that is empty or holds a NUL is
  `invalid_arg` and does not run it. Bytes are
  written to a file of the book's own, removed when the book closes (a
  fatal error, which runs no `finally`, leaves the file, and in PHP its
  directory): in PHP the file is in a directory made for it that only its
  user may enter (on Windows, where PHP's `mkdir` ignores its mode, the
  directory takes the access list of PHP's temporary directory), and the file
  and the directory are removed; in Go the file is readable by its user
  only; `io` when the bytes cannot be written, which does not run the block.
- **What an SDK over the C ABI keeps.** A lock of the book's, taken for
  every call into it and its rows, closes included, as the header asks,
  what a call lends copied out before letting it go; every input passed
  as a copy of its own (an FFI that lets go of the interpreter's lock
  during a call would otherwise let another thread change it); the open
  rows handles, to free what the book's close leaves of them; and the
  failures the engine keeps none of. It closes in the scope rather than
  in a finalizer. A rows object holds its book object. The JS SDK reaches
  the C ABI through the addon, whose objects own the handles and do all of
  this on JavaScript's one thread; the SDK keeps the failures and the rows
  open, to close them with the book.
- **An exception between two lines.** Ruby holds asynchronous exceptions
  off (`Thread.handle_interrupt`) in the open, every locked call and the
  close. A language that cannot (Python's `KeyboardInterrupt` comes at any
  line, though never inside a call into the library) keeps three rules
  instead. .NET has no `Thread.Abort`: between two plain lines comes
  none (a `ThreadInterruptedException` comes only while waiting, as for
  the lock, before any call), and it keeps the same rules against an
  exception of the SDK's own. So does the JVM, whose only exceptions
  between two lines are the deprecated `Thread.stop`'s (gone since Java
  20) and a `VirtualMachineError` (out of memory, out of stack):
  - A handle's slot exists before the call that fills it, and a handle
    leaves the SDK's list before the call that frees it: an exception
    between two lines then leaks a handle at worst, never frees one twice.
  - The result is the product of a close that ran whole. A close an
    exception cut short leaves none: reading it then gives a failure whose
    `error` is `interrupted`, never a success and never a raise. Anywhere
    else the exception itself is the caller's signal, and the result is
    the engine's view of what was read before it.
  - A rows handle is freed by its read's end, its rows object's close, or
    the book's close. Python also frees it in the generator's `finally`,
    which CPython runs on the thread that dropped the generator (or that
    collected it), under the book's lock, reentrant for that reason.
    .NET frees it in the enumerator's `finally`, which runs on the
    caller's thread as the enumeration ends or is disposed (a `foreach`
    does). Java's `Iterator` has no `finally`: its rows object is
    `AutoCloseable`, opened when asked for rather than at the first row,
    and rows neither read to the end nor closed wait for the book's
    close. A runtime whose finalizers run on a thread of their own (the
    JVM's Cleaner, .NET's finalizer) frees nothing there.

  JavaScript needs none of the three: it runs the caller's code and the
  SDK's on one thread, raises nothing between two lines but running out
  of stack or memory, and the addon's objects own the handles, so one the
  SDK drops is freed once, as the garbage collector finalizes it on that
  thread. Its book is the callback's argument, so a close cut short
  throws out of `open` and leaves no result to read. Its rows are a
  generator, freed in its `finally` (a `for...of` that ends or breaks
  runs it) or by the book's close.

  PHP needs none of them either: it runs on one thread, raises nothing
  between two lines but running out of memory or time (both fatal, which
  end the process and the pipes with it) or what a signal handler throws
  between two steps or where a step waits for the CLI
  ([Running the CLI](#running-the-cli)), and holds no handle a second free
  could harm: an exception between two lines leaves a run for the book's
  close to stop at worst. Its rows are a generator, which stops its run in its
  `finally` (a `foreach` that ends or breaks, or the generator dropped,
  runs it) or at the book's close.

  Go needs none of them either: nothing comes between two lines of a
  goroutine but a panic of its own, and a run is a subprocess no second
  stop can harm. Its book is the function's argument, so it raises as Go
  does: `Open` returns the error the function returned, or else the first
  error the book gave it (a CLI that cannot be started, the context done,
  a negative index, which comes at the first row asked for, so that
  `book.SheetAt(i).Rows()` chains), even one the function let pass, with
  the zero result; a panic propagates, the book closed first by a `defer`. Its rows
  are pulled as a `bufio.Scanner`'s lines are (`Next`, `Row`, `Err`),
  their run stopped by their end, their `Close` or the book's close. A
  book takes a lock of its own, so its goroutines may share it; each rows
  object is one goroutine's at a time.

## Text a message quotes

A message of an SDK that quotes a text the SDK did not write (an argument, a key
or a value of the caller's, the CLI's output) keeps it on one line and short.
Every SDK does this:

1. Each run of characters of the general category C (control, format,
   private-use, surrogate and unassigned) and of line and paragraph separators
   becomes one space, at the ends of the text too. Which characters are
   unassigned follows the Unicode version the language has (PHP: its PCRE
   library). In a language whose strings are bytes (PHP, Go and Ruby), of a
   text that is not valid UTF-8 the printable ASCII alone is kept, each run of
   anything else one space. In the others a lone surrogate is one such
   character, and the text around it is kept.
2. Then a text of more than 200 characters (code points) is its first 200 and
   `...`, never cut through a character.

Spaces at either end of a text are kept, as they may be the mistake; only the
quote of the CLI's output is trimmed of them, before the cut. With this rule a
text with format characters, such as emoji joined by U+200D, shows its parts
apart in the quote, while the value itself is unchanged. An error that the
message of an exception wraps keeps its whole text.

The message of a `Diagnostic` an SDK makes itself follows the rule too: it is
one line, and short, whether it quotes a path, an error of the operating system
or the CLI's output. When the quote says less than a text of the caller's, of
the operating system's or of the CLI's stderr, the diagnostic has the whole
message in its [`detail`](#the-detail-of-an-error); what the CLI wrote to stdout
is never there.

The rule does not cover:

- a value the environment gives, such as the path of the engine library or the
  CLI in the message that says it cannot be loaded or run: whoever reads it
  needs all of it, and its line breaks stay;
- the name of a type of the language's (the type of a cell that the engine or
  the CLI returned is quoted);
- the message of a `Diagnostic` that comes from the engine, which the SDK gives
  as it is. The engine keeps the names, keys, values, paths and sentences of the
  operating system it quotes short by itself, with its `Echo` (below), and has
  the whole of a message in [`detail`](#the-detail-of-an-error) when what it
  cuts is the caller's or the operating system's;
- a message of the engine's that refuses a value, such as a `range` of
  `describe-sheet` or a key of a policy: the engine keeps each value short, and
  a second cut would take off the reason after it. The message about a policy
  names every key that is wrong, so it grows with their number;
- an exception that the language, its library or an object of the caller's
  raises and the SDK passes on unchanged, such as the one for a named argument a
  method does not have.

The engine's `Echo`, which quotes in a diagnostic, differs: it removes control
characters, the characters that set the direction of text, line and paragraph
separators and tag characters, keeps the rest (U+200D too), and marks a cut with
`…`. A message here is one sentence, and removing a line feed would join the
words at either side of it.

### The `detail` of an error

The `error` of every result of the engine is
`{"code": CODE, "message": TEXT, "detail": TEXT | null}`, with all three keys
always there. `message` is one short line for a person: the path, the name or
the sentence of the operating system it quotes is an `Echo`. `detail` is the
same sentence with that text whole, its line feeds and control characters
included, and is a string only when it says more than `message`:

| `error.code` | What `message` quotes | `detail` when `message` says less |
| --- | --- | --- |
| `io` | a path (the workbook, the policy file), or what the operating system says | the whole sentence |
| `io` | the name of a part, in the few sentences about a workbook the writer cannot write | `null` |
| `sheet_not_found`, `sheet_ambiguous` | the name asked for | the whole sentence |
| `sheet_not_worksheet`, `sheet_unreadable` | the name the workbook gives the sheet | `null` |
| `workbook_unreadable`, and `sheet_not_found` of an index | nothing | |

So a string in `detail` is the whole of the message, and a `null` says that
`message` is whole or that what it cuts is the workbook's: a workbook is
somebody else's, and decides how long its names are. `detail` has no limit
of its own: it is as long as the path, the name or the sentence of the
operating system it quotes. It is always valid Unicode: a byte of the path of a
workbook to read or of a policy file that is not UTF-8 is U+FFFD in it, and in
`message`. The path in a sentence about the output of `write` is the one of the
temporary file beside it, as the operating system's error writes it: in quotes,
a line feed as `\n` and such a byte as `\xFF`, in both.

The reason after a path or a sheet's name stays in `message` however long the
path or the name is, as only the quoted text is cut. Of a sentence of the
operating system over 200 characters the end is in `detail` alone. A sentence
with the name of a part is cut as a whole, so a long name can take the reason
off it.

The C ABI lends the two with `xlsx_graft_error_message` and
`xlsx_graft_error_detail` when a call returns `XLSX_GRAFT_ERR_IO` (the length of
the detail is 0 for a `null`), and the Node.js addon returns `message` and
`detail` beside `status`. The text output of the CLI and of the MCP tools has
`message` alone. `sheets` and `read` have no result when the file cannot be
opened, in JSON either: a line on stderr says why, with the path whole, its
line feeds too. An element of `diagnostics` that the engine gives has no
`detail` of this kind: `args.detail` of some codes quotes the workbook, and is
an `Echo`.

An SDK's `Diagnostic` has it as `detail` (.NET and Go `Detail`, Java
`detail()`), a string or the language's null (Go: `""`), and two diagnostics
that differ in it alone are not equal where the type compares by value. The SDK
gives the engine's as it is, so an `error` whose JSON has no `detail` key is
JSON the SDK cannot read (`diagnostics_unreadable`; in PHP and Go
`invalid_output` or `exit_status`). A diagnostic the SDK makes itself keeps the
same promise: `message` quotes a text as
[Text a message quotes](#text-a-message-quotes) says, and `detail` is the same
sentence with that text whole when it is another sentence.

| `code` | SDKs | What `message` quotes | `detail` when `message` says less |
| --- | --- | --- | --- |
| `io`: a path the engine does not take (not UTF-8; in .NET, Java and JavaScript, not well-formed UTF-16), when the SDK cannot read its file | Ruby, Python, .NET, Java, JavaScript | the language's error | the whole sentence |
| `io`: a temporary file that cannot be written (in Go, or read back) | PHP, Go | the language's error | the whole sentence |
| `exit_status` | PHP, Go | stderr | the whole sentence, with all of stderr but the ASCII white space at its ends |
| `datetime_unrepresentable` | Ruby, JavaScript, PHP, Go | the name of the time zone (Ruby: the object's `inspect` and its error) | the whole sentence |
| `unknown_value`, `invalid_output`, `diagnostics_unreadable` | those that have the code | what the engine or the CLI returned, or the language's error about it | none: it may be the workbook's |

- **It is always valid Unicode**: in the whole text a byte that is not UTF-8, or
  a lone surrogate, is U+FFFD. Line feeds and control characters stay, so
  whoever writes a `detail` to a log or a terminal escapes it; `message` is the
  line to log. A text the language has already escaped stays as it wrote it:
  Python's error writes the file's name as its `repr` (a line feed as `\n`, a
  byte that is not UTF-8 as `\udcff`), and so do Ruby's `inspect` and the JSON
  string JavaScript writes the time zone's name as.
- **It has no limit of its own**: it is as long as what the caller passed, what
  the operating system says or, for `exit_status`, what the CLI wrote to stderr.
- **In PHP and Go the reason can be in `detail` alone.** The SDK quotes stderr,
  and the error about a temporary file, as one text, and the reason comes after
  the path in it. So the message of `sheets` or `read` for a file that cannot be
  opened (`exit_status`) loses the reason to a long path, where the engine's
  `io` keeps it. In the other SDKs the order is the one of the language's error,
  and most say the reason before the path.
- **`row N: ` goes before both** in a stop of the SDK's own that names the row.
- **An element of `diagnostics` can have one when the SDK made it**: the version
  call lists its failure there, an `exit_status` in PHP and Go.

## Writing in an SDK

How an SDK offers a write session, whichever way it reaches the engine
([the C ABI](#writing-through-the-c-abi)). Ruby's `XlsxGraft::Writer` set
it; a later SDK takes the same shape in its own language's idiom. This
section grows with the SDKs' write methods: so far it holds how a session
starts, ends and stops, its op methods, the values of its cells and how rows
are sent in chunks.

- **A writer, then sessions.** The host's policy goes to the constructor
  (checked there, as for [a verifier](#verifying-in-an-sdk)), the
  caller's rules and dates to each session, in the language's own style:

  | SDK | Constructor | Sessions |
  | --- | --- | --- |
  | Ruby | `Writer.new(policy:, library:)` | `create(output, ...)`, `create_bytes(...)`, `open(input, output, ...)`, `open_bytes(data, ...)`, each with a block; the keywords `targets`, `best_effort`, `allow_functions`, `allow_parts`, `fail_on` (the rules of the first op), `created` and `modified` (the dates `save` writes; `open` takes `modified` only) and, for `create`, `default` (the `default` of the `create` op) |
  | Python | `Writer(policy=None, *, library=None)` | `create(output, build, /, ...)`, `create_bytes(build, /, ...)`, `open(path, output, build, /, ...)`, `open_bytes(data, build, /, ...)`, each taking the function `build`; the same keywords, all keyword-only (`created` and `modified` are an aware `datetime` or a `str`; `open` takes `modified` only: `created` raises `TypeError`) |
  | .NET | `new Writer(JsonObject? policy = null, string? library = null)` | `Create(output, build, ...)`, `CreateBytes(build, ...)`, `Open(input, output, build, ...)`, `OpenBytes(data, build, ...)`, `build` being an `Action<WriteSession>`; the optional arguments `@default`, `created` and `modified` (each a `WriteDate`: a `DateTime` of `Kind` `Utc` or `Local`, or a `DateTimeOffset`), `targets`, `bestEffort`, `allowFunctions`, `allowParts`, `failOn` (`Open` and `OpenBytes` take `modified` only: no `@default` and no `created`) |
  | Java | `new Writer()`, `new Writer(Map<String, ?> policy)`, `new Writer(Map<String, ?> policy, String library)` | `create(output, build)`, `createBytes(build)`, `open(input, output, build)`, `openBytes(data, build)`, each also with an options argument before `build`: a `WriteCreateOptions` (`defaultFont(name, size)`, `defaultRowHeight(height)`, `created(at)`, `modified(at)`, `rules(VerifyRules)`; the dates are an `Instant`) or, for `open` and `openBytes`, a `WriteOpenOptions` (`modified(at)` and `rules(VerifyRules)`: no font, no row height and no `created`). `build` is a `WriteBuild<E>` |
  | JavaScript | `new Writer({ policy, addon })` | `create(output, build)`, `createBytes(build)`, `open(input, output, build)`, `openBytes(data, build)`, and `createAsync`, `createBytesAsync`, `openAsync`, `openBytesAsync` with the same arguments, which wait for the promise `build` returns and return a promise of the result; each also with an options object before `build`: a `WriteCreateOptions` with the keys `default`, `created`, `modified` (each date a `Date`), `timezone` and `rules` (a `VerifyRules`, as `verify` takes it) or, for the `open` methods, a `WriteOpenOptions` with `modified`, `timezone` and `rules` only |
  | PHP | `new Writer(?array $policy = null, ?string $cli = null)` | `create($output, $build, ...)`, `createBytes($build, ...)`, `open($input, $output, $build, ...)`, `openBytes($data, $build, ...)`, `$build` being a callable that takes the `WriteSession`; the named arguments `targets`, `bestEffort`, `allowFunctions`, `allowParts`, `failOn`, `created` and `modified` (each a `DateTimeInterface`) and `default` (an array, its keys snake_case or camelCase); `open` and `openBytes` take `modified` only: `created` and `default` throw `Error` (an unknown named parameter) |
  | Go | `NewWriter(policy map[string]any, opts ...Option)` | `Create(ctx, output, options, build)`, `CreateBytes(ctx, options, build)`, `Open(ctx, input, output, options, build)`, `OpenBytes(ctx, data, options, build)`, `build` being a `func(*WriteSession) error`; `options` is a `WriteCreateOptions` (`Default`, a `map[string]any` with the engine's camelCase keys, `Created` and `Modified`, each a `time.Time` that is not sent when it is the zero time, and `Rules`, a `VerifyRules`) or, for the `Open` methods, a `WriteOpenOptions` with `Modified` and `Rules` only |

  The constructors of PHP and Go do not check the policy, as those of their
  [verifiers](#verifying-in-an-sdk) do not: a policy the engine does not
  take ends the CLI before it reads an op, so `build` is called, the session
  stops at its first send, and the result fails with the `policy_invalid`
  diagnostics.

  A session over paths writes the file at `output` (replaced whole or not
  at all); one in memory takes the input as bytes and returns the workbook
  it wrote as bytes.
- **The block is the session.** The SDK starts the session before it calls
  the block and ends it however the block ends:
  1. The block returns: the SDK sends the `save` op, ends the session
     (the engine verifies the workbook, then saves it), closes the handle and
     returns the result.
  2. The block raises: nothing is saved, the handle is closed and the
     exception is the caller's.
  3. The block leaves with `break`, `return` or `throw` (or the
     language's own early exit): nothing is saved, the handle is closed
     and the exit leaves the block as it would without a session (a `break`
     returns its value, a `throw` reaches its `catch`).
  4. The session's handle could not be made (the library cannot start the
     session's thread): the block is not called and the result fails with an
     `io` `error`, whose `message` and `detail` are the engine's, and its value
     is nil.

  Python takes a function `build(session)` in place of a block, and its four
  cases are: (1) `build` returns, also with a `return` from the middle of
  it: the SDK saves as above; (2) `build` raises (any `BaseException`):
  nothing is saved, the handle is closed and the exception is the caller's;
  (3) has no counterpart in Python: leaving the function without saving
  takes an exception, which is (2); (4) as above, `build` is not called.
  A `build` that returns a coroutine, a generator, an async generator or
  another awaitable is refused with `TypeError`, and nothing is saved:
  `build` is called as a plain function, so the body of the coroutine or
  generator it returns is not executed.

  .NET takes an `Action<WriteSession>` `build`, and its four cases are: (1)
  `build` returns, also with a `return` from the middle of it: the SDK saves
  as above; (2) `build` throws: nothing is saved, the handle is closed and
  the call rethrows the same exception instance, not wrapped; (3) has no
  counterpart in .NET: leaving `build` without saving takes an exception,
  which is (2); (4) as above, `build` is not called. A lambda or a
  method that returns a `Task` does not compile as `build` (CS0619), and for
  an async one held as an `Action<WriteSession>` (an `async void`) the call
  (`Create` and the others) throws `ArgumentException` before the session
  starts. A synchronous lambda that never reaches its end (`s => throw ...`)
  is CS0619 too and needs a cast to `Action<WriteSession>`. A synchronous
  lambda that calls an async function and returns without awaiting it
  (`s => FillAsync(s).ConfigureAwait(false)`, `s => { _ = FillAsync(s); }`, a
  lambda whose body is a call that returns a `ValueTask`) is not detected: the
  workbook is saved when the lambda returns, and a later call on the session
  throws `ObjectDisposedException`.

  Java takes a `WriteBuild<E>` `build`, a function
  `void write(WriteSession session) throws E`, so a `build` that throws a
  checked exception needs no wrapping and the method throws `E`. Its four cases
  are: (1) `build` returns, also with a `return` from the middle of it: the SDK
  saves as above, so a `build` that catches an exception and returns saves the
  ops written before it; (2) `build` throws (a checked exception too): nothing
  is saved, the handle is closed and the method throws the same exception
  instance, not wrapped, with an exception of the close, if any, suppressed in
  it; (3) has no counterpart in Java: leaving `build` without saving takes an
  exception, which is (2); (4) as above, `build` is not called. A `build` that
  returns without waiting for asynchronous work it started
  (`session -> fillAsync(session)`, `thenAccept`) is not detected, by a type or
  at run time: the workbook is saved when `build` returns, the ops that work
  writes afterwards are not saved, the `IllegalStateException` that a method of
  the session throws to that work is not thrown to the caller of the `Writer`'s
  method, and the result is a success. Asynchronous work that only gets data is
  best finished before the `Writer`'s method is called. Asynchronous work that
  uses the session must be waited for inside `build`, before it returns
  (`session -> fillAsync(session).join()`). A test in which that work ends
  before `build` returns passes even when `build` does not wait for it.

  JavaScript takes a function `build(session)`, and its four cases are: (1)
  `build` returns, also with a `return` from the middle of it: the SDK saves as
  above; (2) `build` throws: nothing is saved, the handle is closed and the
  method throws the same value, not wrapped; (3) has no counterpart in
  JavaScript: leaving `build` without saving takes an exception, which is (2);
  (4) as above, `build` is not called. `create`, `createBytes`, `open` and
  `openBytes` save when `build` returns, so a `build` whose type says that it
  returns a promise or a generator does not compile in TypeScript, and at run
  time (JavaScript, or a function whose type hides the promise, such as
  `(session) => void` or one that returns `void | Promise<void>`) nothing is
  saved and the method throws `TypeError`. An async `build` is given to
  `createAsync`, `createBytesAsync`, `openAsync` or `openBytesAsync`, which
  save when the promise of `build` is fulfilled. These methods throw nothing:
  every exception, also one for a wrong argument, rejects the promise they
  return. When the promise of `build` is rejected, nothing is saved and the
  method's promise is rejected with the same reason; when `build` returns no
  promise, nothing is saved and it is rejected with a `TypeError`. While the
  promise of `build` is not settled, neither is the method's: there is no time
  limit and no way to cancel, so a `build` puts a time limit on what it waits
  for. In these methods, `rows`, `appendRows` and `replaceRows` of the session
  also take an async iterable, and then return a promise, which `build` must
  `await`; a synchronous iterable, and a value with both iterators, is taken as
  by `create`, and the row method returns nothing. Until that promise settles,
  no other op is sent: an op method, `rawOp` and a row method given a
  synchronous iterable throw `TypeError`, another row method given an async
  iterable rejects with one, and `stopped` still answers. One exception: when
  the iterator of a synchronous iterable, while a row method reads that
  iterable, calls a row method given an async iterable, the first row method
  sends all its rows before the second one sends any. Every exception of a row
  method given an async iterable rejects its promise, also one for a wrong
  argument, and a session in which such a promise was rejected is not saved:
  when `build` catches the exception and its promise is fulfilled, the `Async`
  method's promise is rejected with the first such exception. When the promise
  of `build` is fulfilled while a row method is still reading, nothing is saved
  and the `Async` method's promise is rejected with a `TypeError`, without
  waiting for the row method or its iterator; the row method rejects with
  `ClosedError` when the iterator then gives a row or ends. A row method that
  was not awaited, and that ended without an exception before the next op and
  before the promise of `build` was fulfilled, is not detected: its rows are
  written. A row method called after `build` ended rejects with `ClosedError`,
  and a call that is not awaited leaves that rejection unhandled. `Async` means
  that the method waits for `build`: each send to the engine, and the save and
  the verification, block the JavaScript thread in these methods too. A
  synchronous `build` that starts asynchronous work and returns neither a
  promise nor a generator (`(session) => { void fill(session); }`) is not
  detected: the workbook is saved when `build` returns, and an op written later
  throws `ClosedError` to that work.

  PHP takes a callable `build`, called with the session, and its four cases are:
  (1) `build` returns, also with a `return` from the middle of it: the SDK
  saves as above and drops the value; (2) `build` throws: nothing is saved, the
  SDK closes the stdin of the CLI without a `save` op, waits for the CLI to
  end, and the method throws the same exception instance, not wrapped; (3)
  `exit()` in `build`: nothing is saved, and the method does not return; the
  CLI is waited for and the temporary files are removed all the same; (4) the
  CLI cannot be started: `build` is not called and the method throws
  `CliNotFoundException`; a temporary file that cannot be written, or a path
  that is empty or holds a NUL, is a failed result (`io`, `invalid_arg`) whose
  value is null, and `build` is not called either. A `build` that returns a
  generator (its body has `yield`), or an object with a `then` method (a
  promise), is refused with `InvalidArgumentException`, and nothing is saved.
  Only the process that made a session uses it. A process forked in `build`
  cannot: each method throws a `ClosedException` there, and so does the
  `Writer`'s method when `build` returns. End it with `exit()` in `build`. The
  call of the parent waits until it has left `build`. The same holds for a
  process that a signal handler forks at any time before the CLI has saved, also
  once `build` has returned: end it with `exit()` in the handler. The SDK tells
  the processes apart by `getmypid`, so it cannot where that is disabled.
  The policy, the input of `openBytes`, and the output of `createBytes` and
  `openBytes` are files in a temporary directory made for the call that only its
  user may enter (on Windows, where PHP's `mkdir` ignores its mode, the
  directory takes the access list of PHP's temporary directory). It is removed
  when the call ends; a fatal error, which runs neither `finally` nor a
  destructor, leaves it.

  Go takes a function `build(session *WriteSession) error`, and its four cases
  are: (1) `build` returns nil: the SDK saves as above, unless the session
  keeps an error (below); (2) `build` returns an error: nothing is saved, and
  the method returns the same error, not wrapped, beside a zero `Result`; (3)
  `build` panics or calls `runtime.Goexit`: nothing is saved, and the panic
  goes on through the method; (4) the CLI cannot be started: `build` is not
  called and the method returns a `*CLINotFoundError`; a temporary file that
  cannot be written, or a path that is empty or holds a NUL, is a failed result
  (`io`, `invalid_arg`) whose value is nil, and `build` is not called either.
  The policy and the workbooks of `CreateBytes` and `OpenBytes` are in a
  temporary folder of the call, as PHP's are. However the method ends, the CLI
  has been waited for and the folder removed. The SDK sends the `save` op only
  when `build` returned nil. An op `save` given to `RawOp` is an error and is
  not sent: the engine saves when its input ends after a `save`, and a `ctx`
  that is done ends the input, whatever `build` returns after that.

  **A session of Go keeps its first error**, where the other SDKs save the ops
  written before an exception that `build` catches. An op method returns an
  error for a mistake in its arguments, for an error that the rows of a row
  method give, for an op while a row method reads (below) and for a `ctx` that
  is done, whose error the session also keeps when `Stopped()`, or a row method
  as a row comes, finds it done. Until `build` ends, every op after it sends
  nothing and returns the same error, and `Stopped()` is true; nothing is saved,
  and the method returns the error when `build` drops it and returns nil. An
  error is easy to drop in Go, and the workbook, which lacks the op, would be a
  success. An op that the engine refuses is no error of an op method: the
  methods return nil, and the result says why. Of the errors that can come
  together, the method returns the one of `build` first, then the one the
  session keeps, then `ctx`'s, when `ctx` is done and the CLI did not end well;
  with none of them it returns the engine's result, so also when `ctx` was done
  but the CLI ended with status 0.

  A goroutine that uses the session must be waited for inside `build`. An op it
  writes after `build` ended is `ErrSessionClosed` to the goroutine, whatever
  error the session keeps, and the workbook may have been saved without it. An
  op the goroutine has not come to yet cannot be detected.

  The SDK holds the ops and sends them once 64 KiB are held, or when `stopped?`
  (Ruby), the `stopped` property (Python and JavaScript), the `Stopped()`
  method (.NET and Go) or `stopped()` (Java and PHP) is asked, or when a row
  method is called and each time it completes an op line, or when the block
  ends, so an op
  the block writes may reach the engine only then. The session has a lock of its
  own, since a write handle takes one call at a time, and ends when the SDK
  starts to save: an op line another thread writes either is sent before the
  `save` op or raises the SDK's closed error (a row method that raises it
  between two lines has sent the lines before, whose rows are saved). In Ruby
  the lock is a Mutex, which a signal `trap` handler cannot take: an op
  written in one raises `ThreadError`, which can interrupt the session (below)
  when the handler does not rescue it. In Python a signal handler runs on the
  main thread, in the middle of whatever the thread runs: the lock is
  reentrant, and an op written in a handler that runs while the session holds
  or sends an op raises `RuntimeError`. When the handler catches it, the call
  the handler ran in goes on. When it does not, the error leaves that call and
  interrupts the session (below). JavaScript's session has no lock: it is used
  on one thread, and no other task runs during a call of it, except while a row
  method waits for the next row of an async iterable, when the session refuses
  every other op (above). PHP's session has no lock either, as PHP runs on one
  thread. An op written in a signal handler that runs while the session holds or
  sends an op throws `ClosedException`, and `stopped()` asked there sends nothing
  and returns the answer known so far. When the handler catches the exception,
  the call the handler ran in goes on. When it does not, the exception leaves
  that call and interrupts the session (below). Go's session has a mutex, so
  that its methods may be called from several goroutines at once: each op is
  sent whole, one after the other. `raw_op(op)` (Ruby: an op Hash,
  Python: an op `Mapping`), `RawOp(JsonObject op)` (.NET),
  `rawOp(Map<String, ?> op)` (Java), `rawOp(op)` (JavaScript: an op object),
  `rawOp(array $op)` (PHP) and `RawOp(op map[string]any)` (Go) write the op as
  one line with the engine's names; its keys are not renamed. In PHP an
  array whose keys are 0, 1, 2 and so on, in that order, is
  written as a JSON array and any other as an object. An empty
  array is `{}` when it is the op itself and `[]` inside it. A `stdClass` inside
  the op is written as an object, so an empty one is `{}`. JavaScript reads
  each value of an op, of `rawOp` and of the op methods below, once, writes what
  it read and checked, and calls no `toJSON`. PHP's `rawOp` refuses the op
  `save` with `InvalidArgumentException` and sends nothing of it: the CLI saves
  when its stdin ends after one, so it would save also when `build` throws. Go's
  `RawOp` refuses it for the same reason, with an error the session keeps
  (above). In the SDKs that write through the C ABI or the Node.js addon, a
  session that ends without `finish` saves nothing. Go writes the keys of a map in
  order, a nil map inside the op as `{}`, a nil `[]any` as `[]`, and a float
  that is a whole number as an integer, but one past 2^53 with an exponent
  (`1e+18`), as the engine takes no integer there (`inexact_integer`). Any other
  `float32` has the fewest digits that read back as that `float32` (`0.1`).
- **The op methods.** The session object has one method for each op
  other than `create`, `open` and `save`, which the SDK sends itself. The Schema
  tests of the JavaScript, PHP and Go SDKs fail when an op of the engine has no
  method, unless it is in their list of the ops without one, which is empty now.
  Every SDK follows these rules:
  - The method is named after the op in the language's style (Ruby and Python:
    snake_case, `set_sheet_state` for `setSheetState`; .NET and Go: PascalCase,
    `SetSheetState`; Java, JavaScript and PHP: the op's own camelCase name,
    `setSheetState`).
  - The op's required keys are positional arguments, in the order of the op's
    table in the engine's reference pages `write-ops-workbook`,
    `write-ops-content`, `write-ops-tables` and `write-ops-links` (`xlsx-graft
    reference <page>`), `sheet` first when the op has one. Its optional keys are
    keyword (named) arguments (Python: keyword-only arguments; .NET and PHP:
    optional arguments whose default is `null`, which can be given by name).
    Java has no keyword arguments: the optional keys are the last arguments of a
    longer overload (`addSheet(name, position)`, `merge(sheet, range,
    clearValues)`; the `columns` of the row methods are an `Iterable` of
    `Map`s), except that `freezePanes(sheet, rows, columns)` has no shorter
    overload (pass `null` for a key to leave out) and that the optional keys of
    `style` and `protectSheet` are one method each of a `StyleFormat` and a
    `ProtectOptions` (`style(name, format)`, `protectSheet(sheet, options)`), as
    those of `addTable` and `hyperlink` are of a `TableOptions` and a
    `HyperlinkOptions`. `hyperlink(sheet, range, options)` has no shorter
    overload, as a link needs a destination. These four are immutable: each of
    their methods returns a new object, and a null argument leaves that method's
    key out of the op (`target(sheet, range)` of a `HyperlinkOptions` leaves
    `target` out only when both are null; a null `sheet` alone is sent as
    `null`, and a null `range` alone is not sent). A null `format` or `options`
    throws `NullPointerException`. JavaScript has no keyword arguments either:
    the optional keys are the keys of an options object, the last argument
    (`addSheet(name, { position })`, `merge(sheet, range, { clearValues })`;
    those of `style` and `protectSheet` are the keys of a `StyleFormat` and a
    `ProtectOptions`, and those of `addTable` and `hyperlink` of a
    `TableOptions` and a `HyperlinkOptions`). In Go they are the fields of an
    options struct, the last argument
    (`AddSheet(name, AddSheetOptions{Position: new(1)})`);
    `FreezePanes(sheet, rows, columns)` has none, and always sends both numbers.
  - A keyword argument left out, or nil (Python `None`), is not sent. A
    positional argument that is nil is sent as `null`, so
    `column_width(sheet, "B", nil)` (Python: `column_width(sheet, "B", None)`;
    .NET: `ColumnWidth(sheet, "B", null)`) removes the width of column B. In
    .NET, giving an argument by position or by name makes no difference: `null`
    for an optional parameter is not sent, and `null` for a required one is
    sent as `null`. In Java too, a null optional argument is not sent and a
    null required argument is sent as `null` (`columnWidth(sheet, "B", null)`).
    In JavaScript, a key of the options that is `null` or `undefined` is not
    sent, and options that are `null` or `undefined` give no key. A required
    argument that is `null` is sent as `null`, and one that is `undefined`
    throws `TypeError`, as do a key the options do not have and options that
    are not a plain object. In PHP, as in .NET, `null` for an optional argument
    is not sent, given by position or by name, and `null` for the `$value` of
    `cell`, the `$width` of `columnWidth`, the `$height` of `rowHeight` or the
    `$range` of `autoFilter` is sent as `null`. Any other value of an optional
    argument is sent, an empty array (`{}`; `[]` for the `$columns` of a row
    method), an empty string, 0 and `false` too.
  - `null` is not sent for an optional argument, so a table with no style is
    asked for with the `tableStyle` `"none"`, which the engine takes as `null`;
    one left out is the engine's `TableStyleMedium2`. The `range` of `autoFilter`
    is required, so null is sent, and removes the filter of the sheet; Go has
    `RemoveAutoFilter(sheet)` for it.
  - The `columns` of `addTable` are sent as a JSON array: an Array in Ruby, a
    `Sequence` in Python (a `str` is sent as a string, which the engine refuses),
    an `IEnumerable<string>` in .NET, an `Iterable<String>` in Java, read once,
    an array in JavaScript, a list array in PHP (another array throws
    `InvalidArgumentException`) and a `[]string` in Go. One that is empty, and
    Go's nil, is sent as `[]`, which the engine refuses. On a sheet the session
    added, `addTable` is called before the rows of the table, which are written
    from the top down. The number of destinations of `hyperlink` is not checked:
    with none the engine stops at `required`, and with two at
    `destinations_too_many`.
  - `cell` may leave `value` out (Ruby and Python: leave the argument out) to
    write the style alone, keeping the cell's value. .NET's `Cell` always takes
    a value; `StyleCell(sheet, at, style, replaceFormat)` writes the style
    alone (the op is `cell`). Java's `cell` always takes a value too, and
    `styleCell(sheet, at, style)` and
    `styleCell(sheet, at, style, replaceFormat)` write the style alone.
    JavaScript's `cell` always takes a value, and one that is `undefined`
    throws `TypeError`; `styleCell(sheet, at, style, { replaceFormat })` writes
    the style alone, and a `style` of it that is `null` or `undefined` throws
    `TypeError`. PHP's `cell` always takes a value too: one that is left out is
    PHP's own `ArgumentCountError`, and `null` empties the cell.
    `styleCell($sheet, $at, $style, replaceFormat:)` writes the style alone.
    Go's `Cell` always takes a value too, nil empties the cell, and
    `StyleCell(sheet, at, style, StyleCellOptions{ReplaceFormat})` writes the
    style alone.
  - In .NET, the cell `JsonObject` given to `Cell` must not have the keys `op`,
    `sheet` or `at`, which the method sets (`ArgumentException`). Its
    `replaceFormat` key and the `replaceFormat` argument are both sent, and the
    argument wins, as in Ruby and Python. In Java, the `Map` given to `cell`
    must not have the keys `op`, `sheet` or `at` (`IllegalArgumentException`),
    and a `replaceFormat` argument that is not null is sent in place of the
    `Map`'s key, so the key is sent once. In JavaScript, the cell object given
    to `cell` must not have the keys `op`, `sheet` or `at` (`TypeError`), and a
    `replaceFormat` of the options that is not `null` is sent in place of the
    object's key, so the key is sent once. In PHP, the array given to `cell`
    must not have the keys `op`, `sheet` or `at` (`InvalidArgumentException`),
    and a `$replaceFormat` that is not null, `false` too, is sent in place of the
    array's key, so the key is sent once. In Go, the `map[string]any` given to
    `Cell` must not have the keys `op`, `sheet` or `at` (an error), and a
    `ReplaceFormat` of the options that is true is sent in place of the map's
    key.
  - The keys of a Hash (Python: a `Mapping`) given as a keyword's value
    (`font:`, `allow:`, and the Hashes inside) may be snake_case or camelCase,
    and are sent as camelCase (.NET: the keys of a `JsonObject` argument; Java:
    the maps given to the methods of `StyleFormat` and `ProtectOptions`, the
    `Map` given to `cell` and each `Map` of `columns`; PHP: the string keys of
    an array given as a named argument, of each array of `$columns`, of a
    tagged cell and of a row with `cells`, and of the arrays inside them: two
    of one array that are the same in camelCase throw
    `InvalidArgumentException`; the keys of the `$rows` themselves are not
    used). `rawOp` renames no key.
    JavaScript and Go rename no key either: the keys inside a value (`font`, `allow`,
    the objects inside, each of `columns`, a tagged cell and a row object) are
    the engine's camelCase names only, and the engine refuses another spelling
    (`unknown_key`). Go writes them in order.
  - The SDK does not check the content of a value (only a class of its own
    for a date or a time checks its parts, when it is made; Go's `Cell` checks
    those of a `Date` and a `TimeOfDay`, which are plain structs, and refuses a
    `Formula` whose `Text` is empty or only white space): a value the engine
    does not take ends the session with an `op_invalid` or `op_refused`
    diagnostic.
  - A method returns nothing (Go: an `error`, above). Once the session has
    stopped, a method sends nothing. In Go it does not look at its arguments
    then either, and returns nil: a `build` that returns the error it is given
    would otherwise put it in the place of the engine's diagnostics.

  An op that has no method is written with `raw_op`. Go's op methods differ from
  Ruby's as follows:
  - An optional argument is a field of an options struct, of a type that can say
    "not given": a pointer, a map, a slice or an `any`, which is not sent when
    it is nil (and a `bool`, only where leaving the key out means `false`). Any
    other value is sent, 0 and an empty string too, so a zero value given by
    mistake is refused by the engine rather than left out of a workbook that is
    then saved. (The options of a read, such as `SheetRequest`, leave zero
    values out: nothing is saved there.)
  - A null width or height, and the null range of a filter, are each sent by a
    method of their own (`ResetColumnWidth`, `ResetRowHeight`,
    `RemoveAutoFilter`). A cell with a format or a formula is a struct (`Cell`,
    `Formula`).
  - While a row method reads its rows, the session takes no other op, on any
    sheet and from any goroutine, the code that gives the rows included; as in
    JavaScript with an async iterable, `Stopped()` still answers. Such an op
    sends nothing and returns `ErrRowsUnfinished` (`errors.Is`), which the
    session keeps: the row method returns it once it is given the next row, and
    so does the `Writer`'s method, and nothing is saved. The SDK compares no
    sheet names, which the engine does by rules of its own. Two sheets are
    written from one read in batches of rows, by turns.

  | SDK | Methods |
  | --- | --- |
  | Ruby | `add_sheet(name, position:)`, `rename_sheet(sheet, name)`, `delete_sheet(sheet)`, `move_sheet(sheet, position)`, `set_sheet_state(sheet, state)`, `activate_sheet(sheet)`, `set_defined_name(name, formula, scope:)`, `remove_defined_name(name, scope:)`, `style(name, font:, fill:, border:, number_format:, alignment:, protection:)`, `rows(sheet, rows, columns:)`, `append_rows(sheet, rows, columns:)`, `replace_rows(sheet, rows, columns:)`, `cell(sheet, at, value = (left out), style:, replace_format:)`, `merge(sheet, range, clear_values:)`, `unmerge(sheet, range)`, `column_width(sheet, columns, width)`, `row_height(sheet, row, height)`, `freeze_panes(sheet, rows:, columns:)`, `protect_sheet(sheet, password:, salt:, spin_count:, allow:)`, `unprotect_sheet(sheet)`, `add_table(sheet, name, at, columns, last_row:, table_style:, filter_buttons:)`, `auto_filter(sheet, range)`, `hyperlink(sheet, range, url:, target:, defined_name:, tooltip:)`, `note(sheet, at, text, author:)` |
  | Python | `add_sheet(name, *, position=None)`, `rename_sheet(sheet, name)`, `delete_sheet(sheet)`, `move_sheet(sheet, position)`, `set_sheet_state(sheet, state)`, `activate_sheet(sheet)`, `set_defined_name(name, formula, *, scope=None)`, `remove_defined_name(name, *, scope=None)`, `style(name, *, font=None, fill=None, border=None, number_format=None, alignment=None, protection=None)`, `rows(sheet, rows, *, columns=None)`, `append_rows(sheet, rows, *, columns=None)`, `replace_rows(sheet, rows, *, columns=None)`, `cell(sheet, at, value=(left out), *, style=None, replace_format=None)`, `merge(sheet, range, *, clear_values=None)`, `unmerge(sheet, range)`, `column_width(sheet, columns, width)`, `row_height(sheet, row, height)`, `freeze_panes(sheet, *, rows=None, columns=None)`, `protect_sheet(sheet, *, password=None, salt=None, spin_count=None, allow=None)`, `unprotect_sheet(sheet)`, `add_table(sheet, name, at, columns, *, last_row=None, table_style=None, filter_buttons=None)`, `auto_filter(sheet, range)`, `hyperlink(sheet, range, *, url=None, target=None, defined_name=None, tooltip=None)`, `note(sheet, at, text, *, author=None)` |
  | .NET | `AddSheet(name, position = null)`, `RenameSheet(sheet, name)`, `DeleteSheet(sheet)`, `MoveSheet(sheet, position)`, `SetSheetState(sheet, state)`, `ActivateSheet(sheet)`, `SetDefinedName(name, formula, scope = null)`, `RemoveDefinedName(name, scope = null)`, `Style(name, font = null, fill = null, border = null, numberFormat = null, alignment = null, protection = null)`, `Rows(sheet, rows, columns = null)`, `AppendRows(sheet, rows, columns = null)`, `ReplaceRows(sheet, rows, columns = null)`, `Cell(sheet, at, value, style = null, replaceFormat = null)`, `StyleCell(sheet, at, style, replaceFormat = null)`, `Merge(sheet, range, clearValues = null)`, `Unmerge(sheet, range)`, `ColumnWidth(sheet, columns, width)`, `RowHeight(sheet, row, height)`, `FreezePanes(sheet, rows = null, columns = null)`, `ProtectSheet(sheet, password = null, salt = null, spinCount = null, allow = null)`, `UnprotectSheet(sheet)`, `AddTable(sheet, name, at, columns, lastRow = null, tableStyle = null, filterButtons = null)`, `AutoFilter(sheet, range)`, `Hyperlink(sheet, range, url = null, target = null, definedName = null, tooltip = null)`, `Note(sheet, at, text, author = null)` |
  | Java | `addSheet(name)`, `addSheet(name, position)`, `renameSheet(sheet, name)`, `deleteSheet(sheet)`, `moveSheet(sheet, position)`, `setSheetState(sheet, state)`, `activateSheet(sheet)`, `setDefinedName(name, formula)`, `setDefinedName(name, formula, scope)`, `removeDefinedName(name)`, `removeDefinedName(name, scope)`, `style(name, format)`, `rows(sheet, rows)`, `rows(sheet, rows, columns)`, `appendRows(sheet, rows)`, `appendRows(sheet, rows, columns)`, `replaceRows(sheet, rows)`, `replaceRows(sheet, rows, columns)`, `cell(sheet, at, value)`, `cell(sheet, at, value, style)`, `cell(sheet, at, value, style, replaceFormat)`, `styleCell(sheet, at, style)`, `styleCell(sheet, at, style, replaceFormat)`, `merge(sheet, range)`, `merge(sheet, range, clearValues)`, `unmerge(sheet, range)`, `columnWidth(sheet, columns, width)`, `rowHeight(sheet, row, height)`, `freezePanes(sheet, rows, columns)`, `protectSheet(sheet)`, `protectSheet(sheet, options)`, `unprotectSheet(sheet)`, `addTable(sheet, name, at, columns)`, `addTable(sheet, name, at, columns, options)`, `autoFilter(sheet, range)`, `hyperlink(sheet, range, options)`, `note(sheet, at, text)`, `note(sheet, at, text, author)` |
  | JavaScript | `addSheet(name, { position })`, `renameSheet(sheet, name)`, `deleteSheet(sheet)`, `moveSheet(sheet, position)`, `setSheetState(sheet, state)`, `activateSheet(sheet)`, `setDefinedName(name, formula, { scope })`, `removeDefinedName(name, { scope })`, `style(name, { font, fill, border, numberFormat, alignment, protection })`, `rows(sheet, rows, { columns })`, `appendRows(sheet, rows, { columns })`, `replaceRows(sheet, rows, { columns })`, `cell(sheet, at, value, { style, replaceFormat })`, `styleCell(sheet, at, style, { replaceFormat })`, `merge(sheet, range, { clearValues })`, `unmerge(sheet, range)`, `columnWidth(sheet, columns, width)`, `rowHeight(sheet, row, height)`, `freezePanes(sheet, { rows, columns })`, `protectSheet(sheet, { password, salt, spinCount, allow })`, `unprotectSheet(sheet)`, `addTable(sheet, name, at, columns, { lastRow, tableStyle, filterButtons })`, `autoFilter(sheet, range)`, `hyperlink(sheet, range, { url, target, definedName, tooltip })`, `note(sheet, at, text, { author })` |
  | PHP | `addSheet($name, $position = null)`, `renameSheet($sheet, $name)`, `deleteSheet($sheet)`, `moveSheet($sheet, $position)`, `setSheetState($sheet, $state)`, `activateSheet($sheet)`, `setDefinedName($name, $formula, $scope = null)`, `removeDefinedName($name, $scope = null)`, `style($name, $font = null, $fill = null, $border = null, $numberFormat = null, $alignment = null, $protection = null)`, `rows($sheet, $rows, $columns = null)`, `appendRows($sheet, $rows, $columns = null)`, `replaceRows($sheet, $rows, $columns = null)`, `cell($sheet, $at, $value, $style = null, $replaceFormat = null)`, `styleCell($sheet, $at, $style, $replaceFormat = null)`, `merge($sheet, $range, $clearValues = null)`, `unmerge($sheet, $range)`, `columnWidth($sheet, $columns, $width)`, `rowHeight($sheet, $row, $height)`, `freezePanes($sheet, $rows = null, $columns = null)`, `protectSheet($sheet, $password = null, $salt = null, $spinCount = null, $allow = null)`, `unprotectSheet($sheet)`, `addTable($sheet, $name, $at, $columns, $lastRow = null, $tableStyle = null, $filterButtons = null)`, `autoFilter($sheet, $range)`, `hyperlink($sheet, $range, $url = null, $target = null, $definedName = null, $tooltip = null)`, `note($sheet, $at, $text, $author = null)` |
  | Go | `AddSheet(name, AddSheetOptions{Position})`, `RenameSheet(sheet, name)`, `DeleteSheet(sheet)`, `MoveSheet(sheet, position)`, `SetSheetState(sheet, state)`, `ActivateSheet(sheet)`, `SetDefinedName(name, formula, DefinedNameOptions{Scope})`, `RemoveDefinedName(name, DefinedNameOptions{Scope})`, `Style(name, StyleFormat{Font, Fill, Border, NumberFormat, Alignment, Protection})`, `Cell(sheet, at, value, CellOptions{Style, ReplaceFormat})`, `StyleCell(sheet, at, style, StyleCellOptions{ReplaceFormat})`, `Rows(sheet, rows, RowsOptions{Columns})`, `AppendRows(sheet, rows, RowsOptions{Columns})`, `ReplaceRows(sheet, rows, RowsOptions{Columns})`, `Merge(sheet, cells, MergeOptions{ClearValues})`, `Unmerge(sheet, cells)`, `ColumnWidth(sheet, columns, width)`, `ResetColumnWidth(sheet, columns)`, `RowHeight(sheet, row, height)`, `ResetRowHeight(sheet, row)`, `FreezePanes(sheet, rows, columns)`, `ProtectSheet(sheet, ProtectOptions{Password, Salt, SpinCount, Allow})`, `UnprotectSheet(sheet)`, `AddTable(sheet, name, at, columns, TableOptions{LastRow, TableStyle, FilterButtons})`, `AutoFilter(sheet, cells)`, `RemoveAutoFilter(sheet)`, `Hyperlink(sheet, cells, HyperlinkOptions{URL, Target, DefinedName, Tooltip})`, `Note(sheet, at, text, NoteOptions{Author})` |

  `rows`, `append_rows` and `replace_rows` take the rows as an Enumerable. A
  row is an Array of cells, or a Hash `{row:, height:, cells:}`. `columns:` is
  an Array of `{type:, style:}` Hashes, one for each column. In Python the rows
  are an iterable, and a row is a `list` or `tuple` of cells or a `Mapping`
  (`{"row": 2, "height": 30, "cells": [...]}`). A `str` or a value that is not
  iterable given as the rows is sent as the value of `rows` unchanged, and the
  engine refuses it; `bytes` and `bytearray` raise `TypeError` (when the
  session has not stopped). A row that is not a `list`, a `tuple` or a
  `Mapping` is sent unchanged. In .NET the rows are an `IEnumerable<object?>`,
  and a row is a sequence of cells (an `IEnumerable`, such as an array or a
  `JsonArray`, but not a `string`, a `JsonObject` or a dictionary), a
  `JsonObject` (`{row, height, cells}`, its keys sent in camelCase and its
  values as JSON) or a `WriteRow`. For any other element (a dictionary, a
  `string`, `null`, a number, the `Row` a reader gives) the method throws
  `ArgumentException`. `null` given as the rows is sent as `"rows":null`, which
  the engine refuses (`wrong_type`). `columns` is an `IEnumerable<JsonObject>`.
  In Java the rows are an `Iterable` or a `Stream` (each row method has both,
  and takes `columns` as the last argument of either; the method does not close
  the `Stream`), and `columns` is an `Iterable` of `Map`s. `null` given as the
  rows is sent as `"rows":null`; a bare `null` literal matches both overloads
  and does not compile. A row is a `Map` (`{row, height, cells}`, its keys sent
  in camelCase; read as a `Map` also when it is an `Iterable` too), an
  `Object[]` or an `Iterable` of cells, and the `cells` of a `Map` are an
  `Object[]` or an `Iterable` (`cells` that is `null` is sent as `null`, which
  the engine refuses); there is no `WriteRow`. Any other element (`null`, a
  `String`, a number, a `Stream`, an array of a primitive type, the `Row` a
  reader gives) is refused with `IllegalArgumentException`. When `array` is an
  `Object[]`, `Arrays.asList(array)` and `Stream.of(array)` make each element
  of the array a row, not the array one row; `Stream.<Object[]>of(array)` makes
  the array one row. In JavaScript the rows are an iterable other than a
  string, and a row is an array of cells or a plain object
  (`{row, height, cells}`, its keys unchanged, `cells` an array or `null`; a
  `row` or a `height` that is `undefined` is left out). Any other element (a
  string, a number, `null`, the `Row` a reader gives) throws `TypeError`. The
  session of an `Async` method also takes an async iterable as the rows.
  `columns` is an array of `{type, style}` objects. In PHP the rows are an
  `iterable` (an array, a generator or another `Traversable`), whose keys are
  not used. A row is a list array of cells (its keys are 0, 1, 2 and so on, in
  that order; `[]` is a row with no cell) or an array with the key `cells`
  (`['row' => 5, 'height' => 30, 'cells' => [...]]`), whose keys are sent in
  camelCase and whose `cells` are a list array, or null, which the engine
  refuses. Any other array and any other element throws
  `InvalidArgumentException`: an array with string keys and no `cells` (such as
  a row of `PDO::FETCH_ASSOC`), an array with both integer and string keys
  (`PDO::FETCH_BOTH`), an array with a gap in its keys (closing the gap would
  move cells to other columns), a `stdClass`, a string, null, the `Row` a reader
  gives. `$columns` is a list array of `['type' => ..., 'style' => ...]` arrays,
  `[]` for a column that declares nothing. `$columns` that are not a list array,
  which would give a declaration to another column, and a column that is not an
  array throw `InvalidArgumentException`; the engine judges what a column holds.
  In Go the rows are an `iter.Seq2[WriteRow, error]`: a function that yields a
  `WriteRow{Cells, Number, Height}` with a nil error, or an error when it cannot
  go on. A function that yields no error for a read that failed ends as a workbook
  with fewer rows: the rows of a `Book` end with a nil `Err()` at a problem in the
  workbook read, which only `Open`'s result says, so `build` returns an error when
  that result is not a success.
  `Cells` is a `[]any` (nil is a row with no cell), and `Number` (the key `row`)
  and `Height` are pointers, not sent when they are nil. `RowsOf(rows...)` makes
  such a function of rows that are held already, each a `[]any` or a `WriteRow`.
  `Columns` is a `[]Column{Type, Style}`, both pointers, `Column{}` for a column
  that declares nothing.
- **Rows in chunks.** An SDK reads the rows of `rows`, `append_rows` and
  `replace_rows` one at a time (Ruby: with `each`; Python: by iterating over
  the iterable; .NET: with `foreach`, which disposes of the enumerator when the
  SDK stops reading the rows; JavaScript: with `for...of`, or with
  `for await...of` for an async iterable, which call the iterator's `return()`
  when the SDK stops reading the rows; PHP: with `foreach`, which does not end
  a generator: the SDK keeps no reference to it, so its `finally` blocks run
  when the row method returns unless the caller holds the generator; when the
  row method throws, the exception may hold the generator too
  (`zend.exception_ignore_args` is off), and they run once the exception is
  dropped; Go: with `for range`, which returns false to the function that gives
  the rows, so that it ends, when the SDK stops reading) and sends them as the
  lines of one or more ops of the same name on the same sheet, each with the
  `op`, `sheet`, `columns` (when given) and `rows` keys, and each at most a size
  the SDK chooses, or at most the policy's `maxOpsLineBytes` when the policy's
  value is smaller (the engine's limit is the policy's `maxOpsLineBytes`, 1 MiB
  when the policy sets none). A line is closed before the row that would make it
  longer than this limit; a row that alone makes a line longer than the limit is
  sent alone, and the engine decides whether it is too large (`too_large`). The
  SDK keeps no row it has sent, so the memory used does not grow with the number
  of rows. Splitting
  changes no meaning: the engine numbers a row that leaves out `row` after the
  last row written, across the ops of the session (for `replaceRows`, the first
  op starts at row 1 and a later op follows the last row of the `replaceRows`
  op before it on the same sheet). Rows that are empty are one op with no rows.
  The first `replaceRows` op of the session on a sheet replaces its rows (rows
  that are empty then remove all of them); a later call on the same sheet
  writes after the last row the `replaceRows` op before it on the same sheet
  wrote.

  A row method first sends the ops the SDK holds, and reads no rows when the
  session has stopped. It sends each op line once the line is complete, and
  when the engine stops the session at that line it reads no more rows (the row
  that closed the line has been read and is not sent). .NET does not call
  `GetEnumerator` when the session has stopped, Java does not call `iterator()`
  and JavaScript does not call `[Symbol.iterator]()` or
  `[Symbol.asyncIterator]()`; in PHP no code of a generator runs and
  `getIterator()` of an `IteratorAggregate` is not called; Go does not call the
  function that gives the rows. In JavaScript and
  PHP, an op that the iterator of the rows (PHP: the generator or iterator)
  writes on the same session is written after the op lines already sent and
  before the line not yet sent. When the engine stops the session at such an
  op, the row method reads rows until the next op line is complete (or the rows
  end) and then no more, and the engine does not read that line; an iterator
  that asks `stopped()` (JavaScript: `stopped`) after the op learns it at once
  (PHP: unless the pipe holds more than 64 KiB, below).
  In JavaScript, an op that the iterator of an async iterable writes throws
  `TypeError` and is not sent. When the iterator of a synchronous iterable
  calls a row method given an async iterable, all the lines of the rows of that
  synchronous iterable are sent before those of the async one.

  In Go, the function that gives the rows is called without the lock of the
  session, so it may wait, read another workbook, and ask `Stopped()`, which
  sends nothing then (asked from another goroutine, it waits while the row method
  sends rows). A row method looks at `ctx` and at the state of the session each
  time the function gives a row or ends, and returns `ctx`'s error, reading no
  more rows, once `ctx` is done. It does not end a wait of the function: one that
  waits, on a channel for example, waits for `ctx.Done()` too and yields
  `ctx.Err()`, and one that ends early tells the goroutine that sends to the
  channel. `build` must wait for a row method that runs
  on another goroutine: when it returns nil before, the `Writer`'s method does
  not wait for the rows, saves nothing and returns `ErrRowsUnfinished`, also when
  the engine had refused an op (which the SDK may not know yet), and the row
  method returns `ErrSessionClosed` once it is given the next row. When a panic
  or `runtime.Goexit` of that function leaves the row method, the session keeps
  `ErrRowsUnfinished`, so nothing is saved when `build` recovers the panic.

  In PHP and Go a row method makes one send for each op line, and lines of
  spaces follow each send (see Stopping, below), so a policy with a small
  `maxOpsLineBytes` makes a row method slow, as does a call for each row. Where
  the pipe to the CLI holds more than 64 KiB, a row method, as `stopped()` does,
  may learn that the session has stopped only at a later op line, and reads rows
  until then.

  A value given as the rows that is not a sequence of rows (Ruby: an object
  without `each`, such as nil; Python: a `str` or a value that is not iterable,
  such as `None`; .NET and Java: `null`) is sent as the value of `rows` (.NET
  and Java: `"rows":null`), and the engine refuses it (`wrong_type`). Python's
  `bytes` and `bytearray` raise `TypeError` instead (when the session has not
  stopped). JavaScript sends `null` as `"rows":null` too, and throws
  `TypeError` for every other value that is not an iterable, and for a string,
  and also for an async iterable given to the session of a synchronous method;
  it throws also when the session has stopped. In PHP a value that is not an
  `iterable` is PHP's own `TypeError`. In Go rows that are nil are an error. In
  Go too, a cell the SDK refuses and an error the rows give are errors the
  session keeps, so nothing is saved; an error of the rows is returned as it is,
  not wrapped. In the other SDKs, a cell the SDK refuses in the
  middle of the rows raises as for any value, and so does an exception raised by
  the caller's own `each` (Python, Java and JavaScript: iterator; .NET:
  enumerator; PHP: generator or iterator): the op lines completed before that
  row have been sent; a block that rescues the exception (Python, .NET, Java,
  JavaScript and PHP: a `build` that catches it) and goes on saves those rows,
  and the rows read after the last completed line are not sent; when the
  exception leaves the block (Python, .NET, Java, JavaScript and PHP: `build`),
  nothing is saved. In JavaScript, saving those rows holds for a synchronous
  iterable only: for an async iterable the row method rejects, and nothing is
  saved, also when `build` catches the exception. Where the engine stopped,
  counted in the elements of the rows the caller gave, is `stop.item` (below).
- **Cell values.** A cell of a row, and the `value` of `cell`, is a
  value of the language. The SDK sends it as follows:

  | SDK | Value | Sent |
  | --- | --- | --- |
  | Ruby | nil | `null`: a row writes no cell; `cell` sends `{"value":null}`, which empties the cell of a sheet the opened workbook had (for a sheet the session added, see the paragraph after this table) |
  | Ruby | String, Integer, Float, true, false | the value as it is, read by the column's type; `cell` sends it as `{"value":...}` |
  | Ruby | Date | `{"date":"YYYY-MM-DD"}` |
  | Ruby | Time | `{"datetime":"YYYY-MM-DDThh:mm:ss.sss"}`, in the Time's own wall-clock time, not converted to UTC |
  | Ruby | `TimeOfDay` | `{"time":"hh:mm:ss.sss"}` |
  | Ruby | `CellError` | `{"error":"#N/A"}` |
  | Ruby | Hash | a tagged cell of the reference page `rows-json`, its keys snake_case or camelCase |
  | Python | `None` | `null`: a row writes no cell; `cell` sends `{"value":null}`, which empties the cell of a sheet the opened workbook had (for a sheet the session added, see the paragraph after this table) |
  | Python | `str`, `int`, `float`, `bool` | the value as it is, read by the column's type; `cell` sends it as `{"value":...}` |
  | Python | `datetime.datetime` (sent as a `datetime`, not as a `date`, although a `datetime` is a `date`) | `{"datetime":"YYYY-MM-DDThh:mm:ss.sss"}`, in the value's own wall-clock time (the `tzinfo` is left out, not converted to UTC), truncated to milliseconds |
  | Python | `datetime.date` | `{"date":"YYYY-MM-DD"}` |
  | Python | `datetime.time` | `{"time":"hh:mm:ss.sss"}`, the `tzinfo` left out, truncated to milliseconds |
  | Python | `datetime.timedelta` | `{"duration":"h:mm:ss.sss"}`, truncated toward zero to milliseconds; one that is still negative after the truncation to milliseconds is sent with `-`, which the engine refuses (a negative value under one millisecond is sent as `0:00:00.000`) |
  | Python | `CellError` | `{"error":"#N/A"}` |
  | Python | `Mapping` | a tagged cell of the reference page `rows-json`, its keys, and the keys of the mappings inside it (in a list too, not in a tuple), snake_case or camelCase; its other values are not converted (a `date` inside it stays a `date`) |
  | .NET | `null` | `null`: a row writes no cell; `cell` sends `{"value":null}`, which empties the cell of a sheet the opened workbook had (for a sheet the session added, see the paragraph after this table) |
  | .NET | `string`, `bool`, an integer from `sbyte` to `ulong`, `double`, `float` | the value as it is, read by the column's type; `cell` sends it as `{"value":...}` |
  | .NET | `DateOnly` | `{"date":"YYYY-MM-DD"}` |
  | .NET | `DateTime`, `DateTimeOffset` | `{"datetime":"YYYY-MM-DDThh:mm:ss.sss"}`, in the value's own wall-clock time (the `Kind` or the offset is left out, not converted to UTC), truncated to milliseconds |
  | .NET | `TimeOnly` | `{"time":"hh:mm:ss.sss"}`, truncated to milliseconds |
  | .NET | `TimeSpan` | `{"duration":"h:mm:ss.sss"}`, truncated toward zero to milliseconds; one that is still negative after the truncation is sent with `-`, which the engine refuses (a negative value under one millisecond is sent as `0:00:00.000`) |
  | .NET | `CellError` | `{"error":"#N/A"}` |
  | .NET | `JsonObject` | a tagged cell of the reference page `rows-json`, its keys, and the keys of the objects inside it, snake_case or camelCase |
  | .NET | `JsonValue` | the JSON value it holds, read by the column's type; `cell` sends it as `{"value":...}` |
  | .NET | `JsonArray` | the JSON it holds, the keys of the objects inside it sent as camelCase; `cell` sends it as `{"value":[...]}`. The engine refuses an array as a cell, in a row and in `cell` (`wrong_type`) |
  | Java | `null` | `null`: a row writes no cell; `cell` sends `{"value":null}`, which empties the cell of a sheet the opened workbook had (for a sheet the session added, see the paragraph after this table) |
  | Java | `String`, `Boolean`, `Byte`, `Short`, `Integer`, `Long`, `Float`, `Double` | the value as it is, read by the column's type; `cell` sends it as `{"value":...}` |
  | Java | `LocalDate` | `{"date":"YYYY-MM-DD"}` |
  | Java | `LocalDateTime`, `OffsetDateTime`, `ZonedDateTime` | `{"datetime":"YYYY-MM-DDThh:mm:ss.sss"}`, in the value's own wall-clock time (the offset and the zone are left out, not converted to UTC), truncated to milliseconds |
  | Java | `LocalTime` | `{"time":"hh:mm:ss.sss"}`, truncated to milliseconds |
  | Java | `Duration` | `{"duration":"h:mm:ss.sss"}`, truncated toward zero to milliseconds; one that is still negative after the truncation is sent with `-`, which the engine refuses (a negative value under one millisecond is sent as `0:00:00.000`) |
  | Java | `CellError` | `{"error":"#N/A"}` |
  | Java | `Map` | a tagged cell of the reference page `rows-json`, its keys, and the keys of the maps inside it (in a `List` too), snake_case or camelCase; its other values are not converted (a `LocalDate` inside it is refused) |
  | JavaScript | `null` | `null`: a row writes no cell; `cell` sends `{"value":null}`, which empties the cell of a sheet the opened workbook had (for a sheet the session added, see the paragraph after this table) |
  | JavaScript | `undefined`, also a hole of an array | not sent: `TypeError`. An empty cell is `null` |
  | JavaScript | `string`, `boolean`, a finite `number` | the value as it is, read by the column's type; `cell` sends it as `{"value":...}` |
  | JavaScript | `CalendarDate` | `{"date":"YYYY-MM-DD"}` |
  | JavaScript | `TimeOfDay` | `{"time":"hh:mm:ss.sss"}` |
  | JavaScript | `Date` | `{"datetime":"YYYY-MM-DDThh:mm:ss.sss"}`, the wall-clock time in the session's `timezone` (UTC when left out). The two instants of an hour that a daylight-saving change repeats are written as the same text. An invalid `Date`, and one whose year in that zone is not from 1 to 9999, is a `RangeError`. An instance of a class derived from `Date` is written as the instant it holds, here and in `created` and `modified`: its own methods are not called |
  | JavaScript | `CellError` | `{"error":"#N/A"}` |
  | JavaScript | a plain object | a tagged cell of the reference page `rows-json`, its keys, and the keys of the objects inside it, unchanged; its other values are not converted (a `Date` inside it is refused). A `style`, `result` or `array` that is `undefined` is left out |
  | PHP | `null` | `null`: a row writes no cell; `cell` sends `{"value":null}`, which empties the cell of a sheet the opened workbook had (for a sheet the session added, see the paragraph after this table) |
  | PHP | `string`, `bool`, `int`, a finite `float` | the value as it is, read by the column's type; `cell` sends it as `{"value":...}`. A `float` is written with the fewest digits that read back as it, whatever the ini settings are |
  | PHP | `CalendarDate` | `{"date":"YYYY-MM-DD"}` |
  | PHP | `TimeOfDay` | `{"time":"hh:mm:ss.sss"}` |
  | PHP | `DateTimeInterface` | `{"datetime":"YYYY-MM-DDThh:mm:ss.sss"}`, in the value's own wall-clock time (the zone is left out, not converted to UTC), truncated to milliseconds. One whose year in its zone is not from 1 to 9999 throws `InvalidArgumentException` |
  | PHP | `CellError` | `{"error":"#N/A"}` |
  | PHP | an array that is not a list array | a tagged cell of the reference page `rows-json`, its string keys, and those of the arrays inside it, snake_case or camelCase; its other values are not converted (a `CalendarDate` inside it is refused) |
  | Go | `nil` | `null`: a row writes no cell; `Cell` sends `{"value":null}`, which empties the cell of a sheet the opened workbook had (for a sheet the session added, see the paragraph after this table) |
  | Go | `string`, `bool`, any integer type but `uintptr`, a finite `float64` or `float32` | the value as it is, read by the column's type; `Cell` sends it as `{"value":...}`. A float is written with the fewest digits that read back as it, and one past 2^53 with an exponent; an integer past 2^53 is sent, and the engine refuses it (`inexact_integer`). A string longer than 32,767 UTF-16 code units is cut to that length and saved, with the diagnostic `cell_truncated`; `FailOn` `warn` in the rules refuses it |
  | Go | `Text` | `{"string":"..."}`, text whatever the column's type is. It is cut as a `string` is |
  | Go | `Date` | `{"date":"YYYY-MM-DD"}`. One that is no day of the years 1 to 9999 is an error. The engine refuses one before the workbook's first day, 1900-01-01 in a new workbook (`date_out_of_range`) |
  | Go | `TimeOfDay` | `{"time":"hh:mm:ss.sss"}`. One with a part out of its range is an error |
  | Go | `time.Time` | `{"datetime":"YYYY-MM-DDThh:mm:ss.sss"}`, in the value's own wall-clock time (the location is left out, not converted to UTC), truncated to milliseconds. One whose year in its location is not from 1 to 9999 is an error. The engine refuses one before the workbook's first day, 1900-01-01 in a new workbook (`date_out_of_range`) |
  | Go | `time.Duration` | `{"duration":"h:mm:ss.sss"}`, truncated toward zero to milliseconds; one that is still negative after the truncation is sent with `-`, which the engine refuses (a negative value under one millisecond is sent as `0:00:00.000`) |
  | Go | `CellError` | `{"error":"#N/A"}` |
  | Go | `Cell{Value, Style}` | what the `Value` is sent as, with `"style"`. The `Style` is always sent, an empty one too, which the engine refuses (`style_undeclared`). A nil `Value` is a cell with a format alone in a row, and an error of the method `Cell` |
  | Go | `Formula{Text, Result, Array, Style}` | `{"formula":"..."}`, with `"result"`, `"array"` and `"style"` where they are not nil. A `Text` that is empty or only white space is an error, and a string `Result` is cut as a `string` is |
  | Go | `map[string]any` | a tagged cell of the reference page `rows-json`, its keys unchanged; its other values are not converted (a `Date` inside it is refused). A nil map is an error |

  On a sheet the session added there is no cell to empty: the engine refuses
  a `cell` whose value is null and that has no style (`required`).

  In Python, a value of a subclass of a type of the table is sent as that type.

  The functions of `Cell` build a tagged cell: `Cell.string`,
  `Cell.number`, `Cell.bool`, `Cell.date`, `Cell.time`,
  `Cell.datetime`, `Cell.duration`, `Cell.error` and `Cell.value`, each
  `(value, style: nil)`, and `Cell.formula(text, result: nil, array: nil,
  style: nil)`. In Ruby, each returns a frozen Hash with the same keys as a
  tagged cell written by hand, and `cell(sheet, at, value, style:)` may leave
  the value out to write the style alone, keeping the cell's value.

  Python's `cell(sheet, at, value, style=...)` may leave the value out too,
  to write the style alone, keeping the cell's value.

  Python's `Cell` has the same functions, with `style` keyword-only (and
  `result`, `array` of `Cell.formula` too). Each call returns a new `dict`.
  `Cell.duration` also takes a `timedelta`, which it writes as the row `datetime.timedelta` of the table does.
  The other functions convert nothing.

  .NET's `Cell` has the same functions in its own names (`Cell.String`,
  `Cell.Number`, `Cell.Bool`, `Cell.Date`, `Cell.Time`, `Cell.DateTime`,
  `Cell.Duration`, `Cell.Error`, `Cell.Value`, each `(value, style)`, and
  `Cell.Formula(text, result, array, style)`), with `style`, `result` and
  `array` optional. Each call returns a new `JsonObject`. `Cell.Duration`
  also takes a `TimeSpan`, which it writes as the row `TimeSpan` of the
  table does. `Cell.Value` and the `result` of `Cell.Formula` take `null`,
  a `string`, a `bool`, an integer from `sbyte` to `ulong`, a `double`, a
  `float` or a `JsonNode` (a copy of it is held), and throw
  `ArgumentException` for another type. The engine refuses a `JsonArray` or
  a `JsonObject` as the value or the result (`wrong_type`). The other
  functions convert nothing.
  A row with a number or a height is a `WriteRow(Cells, Number, Height)`,
  the last two optional.

  Java's `Cell` has the same functions (`Cell.string`, `Cell.number`,
  `Cell.bool`, `Cell.date`, `Cell.time`, `Cell.datetime`, `Cell.duration`,
  `Cell.error` and `Cell.value`, each also with a `style`, and
  `Cell.formula(text)`, `Cell.formula(text, result)` and
  `Cell.formula(text, result, array, style)`: the second argument is the
  result, not a style). Each returns a `Map<String, Object>` that cannot be
  changed, and a null `style`, `result` or `array` adds no key. `Cell.number`
  takes a `Number` that is a `Byte`, `Short`, `Integer`, `Long`, `Float` or
  `Double`, `Cell.bool` a `boolean`, and `Cell.duration` a `String` or a
  `Duration`, which it writes as the row `Duration` of the table does.
  `Cell.value` and the `result` of `Cell.formula` take null, a `String`, a
  `Boolean`, a `Byte`, `Short`, `Integer`, `Long`, `Float` or `Double`. The
  other functions convert nothing.

  Java's `rawOp` takes what `Cell` returns, but converts no cell value (a
  `LocalDate` given to `rawOp` is refused as a value JSON cannot write).

  JavaScript's `Cell` has the same functions (`Cell.string`, `Cell.number`,
  `Cell.bool`, `Cell.date`, `Cell.time`, `Cell.datetime`, `Cell.duration`,
  `Cell.error` and `Cell.value`, each `(value, { style })`, and
  `Cell.formula(text, { result, array, style })`). Each returns a new frozen
  object; an option that is `null` or `undefined` adds no key. These functions
  convert nothing and take `null`, a string, a number or a boolean, except
  `Cell.duration`, which takes a text such as `'36:15:00'` or
  `{ milliseconds: v }`, written as `"h:mm:ss.sss"` truncated toward zero to
  milliseconds (one that is still negative after the truncation is sent with
  `-`, which the engine refuses). A number alone is refused by
  `Cell.duration`, as it does not say its unit. The keys of a tagged cell are
  sent unchanged. `cell` and the row methods take what `Cell` returns;
  `rawOp` takes it too, but converts no cell value (a `Date` given to `rawOp`
  is refused), and a row given to `rawOp` is an object with `cells`, as
  `rows-json` describes it.

  PHP's `Cell` has the same functions (`Cell::string`, `Cell::number`,
  `Cell::bool`, `Cell::date`, `Cell::time`, `Cell::datetime`,
  `Cell::duration`, `Cell::error` and `Cell::value`, each
  `($value, ?string $style = null)`, and
  `Cell::formula($text, $result = null, $array = null, $style = null)`). Each
  returns an array whose keys are the engine's names, and a `$style`, a
  `$result` or an `$array` that is null adds no key. These functions convert
  nothing: `Cell::duration` takes a text such as `'36:15:00'`, and no
  `DateInterval`, which has no fixed length.
  `Cell::durationSeconds($seconds, ?string $style = null)` takes an `int` or a
  `float` of seconds and writes it as `"h:mm:ss.sss"`. It rounds the seconds to
  the nearest millisecond, a half away from zero, where Python, .NET, Java and
  JavaScript truncate: PHP reads an elapsed time as a `float` of seconds, and
  truncation would write some of the values read one millisecond short. One
  that is still negative after the rounding is sent with `-`, which the engine
  refuses. `cell` and the row methods take what `Cell` returns; `rawOp` takes it
  too, but converts no cell value (a `CalendarDate` given to `rawOp` is
  refused), and a row given to `rawOp` is an array with `cells`.

  Go has no such functions: the types of the table say what a cell is, and a
  format is given with a `Cell`, in `Formula.Style` or in `CellOptions.Style`,
  and only in one of them. `RawOp` converts no cell value: it takes none of
  Go's types of the table but the plain ones and the map.
- **Stopping.** The engine ends a session at its first op that is not valid or
  is refused. The block's session object tells with `stopped?` (Ruby), the
  `stopped` property (Python and JavaScript), the `Stopped()` method (.NET and
  Go) or `stopped()` (Java and PHP), which first sends the ops written so far.
  Once it is true, an op the block writes sends nothing, and the result of the session
  says why: its `diagnostics` hold the `op_invalid` or `op_refused` diagnostic
  with the `line` of the op, and no file is written. A block that never asks
  goes on to its end, and the same result comes. An input that cannot be read
  is an `io` `error` of the result: the session reads the input itself, so the
  block is called.

  PHP and Go write to a pipe, and a write to a pipe succeeds before the CLI has
  read it. After the ops of each send the SDK therefore writes lines of spaces
  alone, longer together than the pipe and the read buffer of the CLI hold. The
  engine skips such a line, and counts it in `location.line`. The write ends
  when the CLI has read past the ops, and fails when the engine stopped at one
  of them. No such line is longer than the policy's `maxOpsLineBytes`, and none
  follows the `save` op. The promise is:

  > `stopped()` first sends the ops written so far and answers once the engine
  > has read them, so it is true right after the op that stopped the session. A
  > `true` is always right. Where the pipe to the CLI holds more than 64 KiB
  > (Linux with a page size above 4 KiB), `stopped()` may still be false right
  > after that op, and is true at a later call; the result of the session is the
  > same either way, except that its `stop` is then null.

  This promise is verified on Linux with pages of 4 KiB (`make sdk:verify:php`,
  `make sdk:verify:go`), and on no other system. Go's `Stopped()` is also true
  once `ctx` is done, whether or not ops are held, once the session keeps an
  error, and after `build` ended, where the others raise.

  `result.value.stop` (Ruby and Python `WriteOutputStop(call, item)`, .NET
  `WriteOutputStop(Call, Item)`, Java `result.value().stop()`, a
  `WriteOutputStop` with `call()` and `item()`, JavaScript
  `result.value?.stop`, a `WriteOutputStop` with `call` and `item`, PHP
  `$result->value?->stop`, a `WriteOutputStop` with `call` and `item`, Go
  `result.Value.Stop`, a `*WriteOutputStop` with `Call` and `Item`) says which
  call of the block the engine stopped the session at: `call` counts the op
  methods the block called, from 0 (`raw_op` included, as are .NET's `RawOp`
  and Go's, and Java's, JavaScript's and PHP's `rawOp`; .NET's and Go's `StyleCell` and
  Java's, JavaScript's and PHP's `styleCell` count as one call; in Java and JavaScript, a
  call that threw is counted too, and in PHP a call that threw an
  `InvalidArgumentException` or an exception of the rows it was given is, but not
  one that PHP refused itself: an argument missing, of a wrong type or of an
  unknown name; Go's `Stopped()` is not counted); `item` says which element of
  the rows given to a row method the engine stopped at, from 0 (Ruby: an Integer; Python: an
  `int`; .NET: an `int?`; Java: an `Integer`; JavaScript: a `number | null`; PHP:
  an `?int`; Go: an `*int`):
  when the diagnostic's `location.line` is a line of a row method's ops and its
  `location.pointer` is `/rows/N` or a pointer under it (`/rows/N/cells/0`),
  `item` is the number of the element the line starts at plus N. It is nil when
  the pointer is neither `/rows/N` nor a pointer under it (`/sheet`,
  `/columns/0/type`, none for `too_large`) and for a call that is not a row
  method. It is set only when the engine stopped the session at the send of an
  op a call of the block wrote. It is nil when the session stopped at the
  `create`, `open` or `save` line, at a fault the engine finds when the
  session ends after the last chunk is sent (not at a send; the
  `location.line` of its diagnostic is the line of the op, which may be in any
  chunk), when the engine stopped the session for a fault whose diagnostic has
  no `location.line` (a part of the input workbook that cannot be read, or an
  `io` error), and when it did not stop. The SDK adds it to the value, not to
  the diagnostics: the `location.line` of a diagnostic is the line of the
  NDJSON the SDK sent. In PHP and Go it is also null when the write of the send
  that held that op succeeded, which can happen where the pipe to the CLI holds more
  than 64 KiB (above).
- **The result** is a `Result`: `success?` is the engine's `ok`, `error`
  is set only when the host or the engine failed (`io`, `panic`, and the
  SDK's own `null_arg`, `unknown_status` and `diagnostics_unreadable`, as for
  [a verifier](#verifying-in-an-sdk)), and `diagnostics` are the
  engine's, `origin` aside. A session that stopped, or whose workbook
  did not verify, fails with the engine's diagnostics and no `error`. In
  JavaScript an `error` that is not null is a failure whatever `ok` is.

  Its value is a `WriteOutput`, also for a result that failed. It is nil
  (Python `None`; .NET, Java and JavaScript `null`) only when the SDK got no
  result JSON from the engine that it could read: a status other than OK, JSON
  it cannot read, or a session that could not start. It holds `workbook` (the
  bytes of a session in memory that is ok), `sheets`, `styles_part` and
  `carried_diagnostics`, which are the keys of the engine's result ([Writing
  (`write`)](#writing-write)), and `stop`. When the result is not ok,
  `workbook` is nil, `sheets` is empty and `styles_part` is nil.
  `carried_diagnostics` is empty when the workbook written was not verified.
  The Python classes are frozen dataclasses whose `sheets` and
  `carried_diagnostics` are tuples, and the `repr` of `WriteOutput` shows
  `workbook` as its length only. The .NET classes are sealed records whose
  `Sheets` and `CarriedDiagnostics` are `IReadOnlyList`s; `WriteOutput`
  overrides equality (two are equal when their workbooks hold the same bytes
  and their lists the same elements, and their styles parts and stops are
  equal), and its `ToString` shows `Workbook` as its length only. The Java
  classes are final, with one accessor for each value; the lists they return
  cannot be changed. They do not override `equals`, the `toString` of
  `WriteOutput` shows `workbook` as its length only, and `workbook()` returns
  the array itself, not a copy. The JavaScript objects are frozen, and so are
  the arrays `sheets` and `carriedDiagnostics`, but not the bytes of `workbook`;
  their attributes are camelCase, and the classes have no equality of their own.

  PHP's classes are `final readonly`, with camelCase properties. The value is
  null only when the CLI gave no result (`exit_status`, `invalid_output`, as for
  [`write`](#writing-write)), when `build` was not called (above), and when the
  workbook of `createBytes` or `openBytes` cannot be read from its temporary
  file (`io`). Go's value, a `*WriteOutput`, is nil in the same cases and beside
  an error. Its `Sheets` and `CarriedDiagnostics` are nil when they are empty.

  | SDK | Value | Sheet | Styles part | Stop |
  | --- | --- | --- | --- | --- |
  | Ruby | `WriteOutput` | `WriteOutputSheet(name, added, first_row, last_row, rows_op)` | `WriteOutputStylesPart(cell_formats, cell_formats_added)` | `WriteOutputStop(call, item)` |
  | Python | `WriteOutput` | `WriteOutputSheet(name, added, first_row, last_row, rows_op)` | `WriteOutputStylesPart(cell_formats, cell_formats_added)` | `WriteOutputStop(call, item)` |
  | .NET | `WriteOutput` | `WriteOutputSheet(Name, Added, FirstRow, LastRow, RowsOp)` | `WriteOutputStylesPart(CellFormats, CellFormatsAdded)` | `WriteOutputStop(Call, Item)` |
  | Java | `WriteOutput` | `WriteOutputSheet` with `name()`, `added()`, `firstRow()`, `lastRow()`, `rowsOp()` | `WriteOutputStylesPart` with `cellFormats()`, `cellFormatsAdded()` | `WriteOutputStop` with `call()`, `item()` |
  | JavaScript | `WriteOutput` | `WriteOutputSheet` with `name`, `added`, `firstRow`, `lastRow`, `rowsOp` | `WriteOutputStylesPart` with `cellFormats`, `cellFormatsAdded` | `WriteOutputStop` with `call`, `item` |
  | PHP | `WriteOutput` | `WriteOutputSheet` with `name`, `added`, `firstRow`, `lastRow`, `rowsOp` | `WriteOutputStylesPart` with `cellFormats`, `cellFormatsAdded` | `WriteOutputStop` with `call`, `item` |
  | Go | `*WriteOutput` | `WriteOutputSheet{Name, Added, FirstRow, LastRow, RowsOp}` | `*WriteOutputStylesPart{CellFormats, CellFormatsAdded}` | `*WriteOutputStop{Call, Item}` |
- **An interrupted session** (Ruby, Python, Java, JavaScript and PHP). An
  exception raised from outside the code that runs (Ruby: `Thread#raise`, which
  `Timeout` uses, Ctrl-C, and an exception a `trap` handler does not rescue;
  Python: a `KeyboardInterrupt` or another exception of a signal handler) can
  come after the engine took the lines of a send and before the SDK removed them
  from the lines it holds. The SDK cannot tell then whether the engine took
  them. It never sends them again, which could write rows twice, and never saves
  the workbook, which could lack them:
  - The session is interrupted when an exception leaves the SDK's code that holds
    a line, sends the lines held or removes them. The SDK records the session as
    interrupted before that code and removes the record at the end of that code,
    so it does not depend on the exception being rescued. An exception that comes
    anywhere else (in the block's own code, in the `each` of the rows, or in the
    SDK's code that makes the JSON of an op) does not interrupt the session.
    `stopped?` (`stopped`) is then false, and none, some or all of the op may be
    written, so the READMEs tell the caller to write again from the start.
  - The block gets the exception itself. When the block does not rescue it, the
    writer's call raises it.
  - When the block rescues it, each op after that sends nothing and raises
    `SessionInterrupted` (Ruby) or `SessionInterruptedError` (Python). `stopped?`
    (`stopped`) is true and raises nothing, so that a block that asks in an
    `ensure` (`finally`) still ends with its own exception. When the block ends,
    the writer's call raises the same error and returns no `Result`; the `cause`
    (`__cause__`) is the exception that interrupted the session. A Ruby block that
    leaves with `break` saves nothing and raises nothing, as without an interrupt.
  - In Ruby and Python the error is not the closed error, since the caller
    answers the two differently: an interrupted session is written again from
    the start, and a session used after its block is a mistake in the code. It
    is not a failed `Result`, as when the engine stops a session, since the
    ops after the interrupt would then look written to a block that rescued
    the exception.

  In .NET no exception comes from outside between the engine's return from a send
  and the removal of the lines, so its sessions are not interrupted.

  In Java the only exception from outside is that of `Thread.stop`, which
  older versions of Java have (`Thread.interrupt` throws nothing in the SDK),
  but an `Error` such as `OutOfMemoryError` can be thrown between the engine's
  return from a send and the removal of the lines. It interrupts the session
  as above. When `build` catches the `Error` and goes on, each op after that
  sends nothing and throws `IllegalStateException`, whose cause is the
  `Error`; `stopped()` is true; and the `Writer`'s method throws the same when
  `build` returns. Java has no exception type of its own for this: the session
  throws `IllegalStateException` both here and when it is used after `build`
  returned, and of these two only the exception of an interrupted session has
  a cause, the `Error`.

  In Go no exception comes from outside either, so its sessions are not
  interrupted: a send that `ctx` ends is an error the session keeps (above).

  In JavaScript no exception comes from outside, but the `RangeError` of a stack
  overflow can be thrown between the engine's return from a send and the removal
  of the lines, when `build` calls the session near the end of the stack. It
  interrupts the session as above. When `build` catches the `RangeError` and goes
  on, each op after that sends nothing and throws `ClosedError`, whose `cause` is
  the `RangeError`; `stopped` is true; and the `Writer`'s method throws the same
  when `build` returns (an `Async` method's promise is rejected with it when the
  promise of `build` is fulfilled, also when a row method given an async iterable
  was rejected or is still reading). A `ClosedError` for a session used after its
  `build` ended has no `cause`.

  In PHP the exception from outside is one that a signal handler throws (the
  `pcntl` extension). It interrupts the session as above. When `build` catches
  it and goes on, each op after that sends nothing and throws
  `ClosedException`, whose previous exception is the one that interrupted the
  session; `stopped()` is true; and the `Writer`'s method throws the same when
  `build` returns. A `ClosedException` for a session used after its `build`
  ended, one for an op that a signal handler writes while the session holds or
  sends an op, and one for a session used in a forked process, has no previous
  exception. The handlers of the application are
  kept out of the steps of the SDK as [Running the CLI](#running-the-cli) says:
  a signal handler runs when the step has ended, and what it throws is thrown
  then (after a write to the CLI, it interrupts the session as above). While
  the SDK waits for the CLI to save, a signal handler runs as PHP runs it. Once
  a call is ending after an exception or `exit()`, the handlers run when the CLI
  has ended and the files are removed. This cleanup has a limit: when a signal
  handler throws as the SDK starts to end the CLI and remove the temporary
  folder, and throws again for another signal as the SDK starts that again, the
  CLI and the folder may stay while the application holds the exception. The SDK
  starts that twice more when the exception is dropped, and the folder stays
  when the handler throws both times. After `exit()`, the folder stays when the
  handler throws both times too. In both cases, one `exit()` of the handler as
  the SDK starts that is enough for the folder to stay. A session has no time
  limit: a signal handler that throws does not end a CLI that does not end. An
  exception that comes once the `save` op is sent, or while the SDK waits for
  the CLI to save, is thrown by the `Writer`'s method after the CLI has ended;
  the workbook may then be saved, whole.
- **What raises**, besides an interrupted session, is a mistake of the caller's:
  a policy the engine does not take (the constructor: Ruby `PolicyInvalid`), a
  block missing, a path that is not UTF-8 (the engine takes no other, and unlike
  a verification the SDK cannot read the file and send its bytes, as the output
  is a file), an op or rules JSON cannot write, a cell of a class the table of
  Cell values does not list (Ruby: a Symbol, a BigDecimal or a DateTime, for
  example; a DateTime too, although it is a Date), a cell Hash that has `style`
  while the `style:` keyword is given too, a cell Hash with a key the `cell`
  op sets itself (`op`, `sheet`, `at`), and a part of a `TimeOfDay` that is not
  an Integer in its range (when it is made) (Ruby `ArgumentError`), and a session
  object used after its block ended (Ruby `ClosedError`). A setup with no engine
  library raises `LibraryNotFound`; the C ABI's INVALID_ARG, which only a call
  the SDK built wrongly gets, raises `Error`.

  Python raises `PolicyInvalidError` (the constructor), `TypeError` (a
  `build` that is not callable or that returns a coroutine, a generator, an
  async generator or another awaitable; a value JSON cannot write; a date
  that is neither a `datetime` nor a `str`), `ValueError` (an input or output
  path that is not UTF-8, a naive `datetime`, a `datetime` whose year in UTC
  is outside 1 to 9999, a NaN, an infinity or a lone surrogate in an op) and
  `ClosedError` (a session used after `build` returned), each as the Ruby
  ones above. A cell value of a type the table
  of Cell values does not list, and a cell `Mapping` with the key `style`
  (even when its value is `None`) while `style=` is given, raise `TypeError`.
  A cell `Mapping` with the key `op`, `sheet` or `at`, which the `cell` op
  sets itself, raises `ValueError`.
  A value given to an op method that JSON cannot write (for example a
  `Decimal`, or a `date` inside a `Mapping`) raises `TypeError`, whose message
  ends with a hint: give a date or a time as the value of the cell itself, or
  as text in `Cell.date(...)` and the like.

  .NET throws `PolicyInvalidException` (the constructor),
  `ArgumentNullException` (a null `build`, `output` or `input`),
  `ArgumentException` (an async `build`, a date that is a `DateTime` of
  `Kind` `Unspecified` or `default(WriteDate)`, an input or output path that is
  not Unicode (it holds a lone surrogate), a value JSON cannot write in an
  op, a cell or `default` (a NaN, an infinity, a string holding a lone
  surrogate, a `JsonValue` holding what is not a JSON value, such as a
  `decimal` or a `DateTime`, the same key twice in a parsed object, or
  nesting more than 1000 deep), a policy JSON cannot write (a NaN or an
  infinity, for example), a cell value of a type the table of Cell values
  does not list, a value that `Cell.Value` or the `result` of `Cell.Formula`
  does not take, a cell `JsonObject` that has the key `style` (even when its
  value is null) while the `style` argument is given too, a cell `JsonObject`
  that has the key `op`, `sheet` or `at`, an element of the rows of a row
  method that is not a row, a column width or a row height that is NaN or an
  infinity, an overload that takes a `Task`-returning `build` called by
  reflection) and
  `ObjectDisposedException` (a session used after
  `build` returned). A setup with no engine library throws
  `LibraryNotFoundException`, and the C ABI's INVALID_ARG throws
  `XlsxGraftException`.

  Java throws `PolicyInvalidException` (the constructor),
  `NullPointerException` (a null `output`, `input`, `data`, `build` or options
  argument, a null name or size of `defaultFont`, a null `format` of `style` or
  a null `options` of `protectSheet`, `addTable` or `hyperlink`),
  `IllegalArgumentException` (an input or
  output path that cannot be encoded as UTF-8 (it holds an unpaired surrogate),
  a rule or a font name that cannot be encoded as UTF-8, a date whose year
  in UTC is not from 1 to 9999, a number of `defaultFont` or
  `defaultRowHeight` that is NaN, infinite or not a `Byte`, `Short`, `Integer`,
  `Long`, `Float` or `Double`, a policy or an op that JSON cannot write, a
  number of `Cell.number` that is NaN, infinite or not one of those six number
  types (a `BigDecimal` or a `BigInteger`, for example), a value of
  `Cell.value` or a `result` of `Cell.formula` that is NaN, infinite or of a
  type they do not take, a cell value of a type the table of Cell values does
  not list, an element of the rows of a row method that is not a row, a cell
  `Map` that has the key `style` while the `style` argument is given too, a
  cell `Map` that has the key `op`, `sheet` or `at`, a value inside a map that
  is not null, not a `String`, `Boolean`, `Map` or `List`, and not a finite
  number of one of those six number types (a `BigDecimal`, a `BigInteger`, a
  `LocalDate`, an `Object[]` or a `Set`, for example; `rawOp` and the policy
  also take a `BigDecimal` and a `BigInteger`), a column width or a row height
  that is NaN, infinite or not one of those six number types, and a string in
  an op that cannot be encoded as UTF-8) and `IllegalStateException` (a session
  used after `build` returned, and an interrupted session, above). Large
  rules are not refused by the SDK: a `create` or `open` line longer than the
  policy's `maxOpsLineBytes` is an `op_invalid` diagnostic of the result. A
  setup with no engine library throws `LibraryNotFoundException`, and the C
  ABI's INVALID_ARG throws `XlsxGraftException`. An exception of `build` is
  thrown as the same instance, not wrapped (above).

  JavaScript throws `PolicyInvalidError` (the constructor), `TypeError` (a
  `build` that is not a function, a `build` of `create`, `createBytes`, `open`
  or `openBytes` that returns a promise or a generator, a `build` of an `Async`
  method that returns no promise, options (the constructor's too), `rules` or a
  policy that are not a plain object (an instance of a class such as a `Map`, a
  value of `JSON.rawJSON`, an object that inherits an enumerable key, or one
  whose prototype has a prototype other than `null`, as that of
  `Object.create({})` has), a key the options or the `rules` do not have (for
  example `created` or `default` for an `open` method, or a rule such as
  `targets` given as an option instead of inside `rules`), a date that is not a
  `Date`, `data` that is not a `Uint8Array`, a `timezone` or an `addon` that is
  not a string, a path that is not a string or a `file:` URL, a URL that Node.js
  makes no path of, and in the policy, the `rules`, an op or `default` a value
  of a type JSON does not have: a `BigInt`, a function, a symbol, an object of a
  class such as a `Date` or a `Map`, a value of `JSON.rawJSON`, an object that
  contains itself, an object with an enumerable key that is a symbol, and
  `undefined`, except that a key whose value is `undefined` is left out inside
  the policy, the `rules` and `default`, inside a value of an options object of
  an op method, for `row` and `height` in a row object and, for `style`,
  `result` and `array`, in a tagged cell; of the op methods, a
  required argument that is `undefined`, a `value` of `cell` that is
  `undefined`, a `style` of `styleCell` that is `null` or `undefined`, options
  that are not a plain object or have a key the method does not have, rows
  that are not an iterable or `null`, a string given as the rows, an async
  iterable given as the rows to the session of a synchronous method, an op while
  a row method is reading an async iterable (a row method given an async
  iterable rejects with it), a `build` of an `Async` method whose promise is
  fulfilled while a row method is reading, an element of the rows that is
  neither an array nor a plain object, `cells` of a row object that are not an
  array or `null`, a cell of a type the table of Cell values does not list, a
  style given both in a cell object and in the options, and a cell object with
  the key `op`, `sheet` or `at`), `RangeError` (an input or output path that
  holds a lone surrogate, a `Date` that is invalid or whose year is not from 1
  to 9999, a `timezone` that `Intl` does not take, in the
  policy, the `rules`, an op or `default` a NaN or an infinity, a policy or
  `rules` nested more than 100 deep, and in an op or `default` a string that
  holds a lone surrogate) and `ClosedError` (a session
  used after its `build` ended, and an interrupted session, above). The errors
  for the arguments of a `Writer`'s method are
  thrown before the session starts, so `build` is not called; those of an op
  method are thrown to `build`, also once the session has stopped, except for
  the rows and their cells: a row method reads no rows then. A lone surrogate in
  a string of the policy or the `rules` is sent as U+FFFD, as for a verifier. As
  in Java, the SDK does not refuse large rules: a `create` or `open` line longer
  than the policy's `maxOpsLineBytes` is an `op_invalid` diagnostic of the
  result. A
  setup with no engine addon, or with one that cannot be loaded or lacks a
  function a `Writer` calls, throws `LibraryNotFoundError`, and the C ABI's
  INVALID_ARG throws `XlsxGraftError`. The functions of `Cell` throw `TypeError`
  (a value that is `undefined`; a value or an option that is a `BigInt`, a
  function, a symbol or an object, other than the `{ milliseconds: v }` of
  `Cell.duration`; options that are not a plain object; an option the function
  does not have; and for `Cell.duration` a number, an object whose keys are not
  `milliseconds` alone and a `milliseconds` that is not a number) and
  `RangeError` (NaN, an infinity or a string that holds a lone surrogate). The
  constructors of `CalendarDate`, `TimeOfDay` and `CellError` throw `TypeError`
  (a part that is not a number, a `text` that is not a string) and `RangeError`
  (a number that is not a whole number in the range of the part, or a day the
  month does not have).

  PHP throws `InvalidArgumentException` (a policy that JSON cannot write or that
  has two keys of one array that are the same in camelCase, in the
  constructor; an element of `targets`, `bestEffort`, `allowFunctions` or
  `allowParts` that is not a string; a rule that is not UTF-8; a date whose year
  in UTC is not from 1 to 9999; a `default` with two keys of one array that are
  the same in camelCase; the op `save` given to `rawOp`; in `default` or
  `rawOp`, NAN, INF, a string or a key
  that is not UTF-8, arrays nested more than 512 deep, and a resource or an
  object, such as a `DateTimeInterface` or an enum, except a `stdClass` in
  `rawOp`; a `build` that returns a generator or an object with a `then`
  method; in the arguments of the other op methods, what `default` refuses; a
  cell value the table of Cell values does not list, such as a `DateInterval`, an
  enum, a `Stringable`, a list array or an empty array, and a date-time whose
  year is not from 1 to 9999; a cell array that has the key `style` while the
  `$style` argument is given too, and one that has the key `op`, `sheet` or `at`;
  an element of the rows that is not a row, `cells` of a row that are not a list
  array or null, `$columns` of a row method or of `addTable` that are not a list
  array, and a column of a row method that is not an array; a value of
  `Cell::number` or `Cell::value` or a result of `Cell::formula` that is NAN or
  INF; seconds of `Cell::durationSeconds` that are NAN or INF or whose
  milliseconds an `int` does not hold),
  `CliNotFoundException` (no CLI is found, in the constructor, or it cannot be
  started) and `ClosedException` (a session used after its `build`
  ended, an op that a signal handler writes while the session holds or sends an
  op, an interrupted session, and a session used in a forked process, above).
  An argument of a wrong type, one that is missing, and a named argument the
  method does not have, are PHP's own
  `TypeError`, `ArgumentCountError` and `Error`. The errors for the arguments of
  a `Writer`'s method are thrown before the CLI starts, so `build` is not called;
  those of an op method are thrown to `build`, also once the session has stopped,
  except for the rows and their cells: a row method reads no rows then. A path
  that is not UTF-8 is not refused: it goes to the CLI as it is. The message of
  an `InvalidArgumentException` for the policy, the `default` or an op quotes a
  key of the caller's arrays, or the JSON pointer that holds it, as
  [Text a message quotes](#text-a-message-quotes) says.

  Go returns an error from `NewWriter` for a policy that JSON cannot write and
  for no CLI found (`*CLINotFoundError`), and from the methods, beside a zero
  `Result`, for `Default` with a value that is not nil, a string that is UTF-8, a
  bool, an integer, a finite float, a `map[string]any` or a `[]any`, or nested
  more than 512 deep (the `create` op it is sent in counted), a rule that is not
  UTF-8, a date whose year in UTC is not from 1 to 9999, and a CLI that cannot
  be started (`*CLINotFoundError`). These
  come before the paths are looked at, or in the last case before the session
  starts, so `build` is not called. `RawOp` returns an error for what `Default`
  refuses, except a `json.Number` that is a number of JSON, for an op `save`,
  and `ErrSessionClosed` after `build` ended. The other op methods return
  `ErrSessionClosed` too, and an error for an argument, or a value inside one,
  that `Default` refuses, and `Cell` and the row methods also for a value whose
  type the table of Cell values does not list: the type is taken as it is and no
  value is converted, so a type of the caller's own, a pointer (nil or not), a
  `[]byte` and a `json.Number` are errors. They return one too for the values
  that the table says are an error, for a `Cell` whose `Value` is a `Cell`, a
  `Formula` or a map, for a `Formula` whose `Text` is empty or only white space
  or whose `Result` is not nil, a `string`, a `bool`, an integer or a finite
  float, and `Cell` alone returns one for a `Cell` whose `Value` is nil, for a
  map with the key `op`, `sheet` or `at`, and for a style given by both the
  value and `CellOptions`. The message names the call and the place (`xlsxgraft:
  call 12: RawOp: rows[3].cells[2]: ...`, `xlsxgraft: call 3: Cell("Sales",
  "B2"): a main.Decimal is no cell value: WriteSession.Cell lists the types of
  one, and a value of another type is not converted`), and quotes each text as
  [Text a message quotes](#text-a-message-quotes) says. The error of a policy
  that cannot be written as JSON quotes the message of `json.Marshal`'s error in
  the same way. For a cell value of a type
  that is not listed, the message does not say what to give in its place: that
  depends on what the type means and on the sheet written. As for a verifier, a string of the policy that is not UTF-8
  is sent as U+FFFD, and a path that is not UTF-8 goes to the CLI as it is.
