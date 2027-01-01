# Contributing

## What you need

- Docker. Every check runs in a container, so you do not need a Rust toolchain
  on the host.
- GNU Make 4 or newer. macOS ships 3.81, which the Makefile refuses. Install
  Homebrew's make and put it first on `PATH`:

  ```sh
  export PATH="$(brew --prefix make)/libexec/gnubin:$PATH"
  ```

## Writing code

Read [docs/guidelines.md](docs/guidelines.md) first: file length and how to
split a module, where tests go, the coverage bar, and the rules for untrusted
input. Most of it is enforced by the check below.

## Checking a change

```sh
make verify
```

It runs every part's checks; today that is `make engine:verify`,
`make release:dry-run` (the packages a release publishes, built and checked
the way their registries do; nothing is published) and `make sdk:verify`, every SDK on every language version it supports. While
iterating, `make verify LATEST=1` runs each SDK on its latest version only,
which is faster; run the whole `make verify` before asking for a review.

`make engine:verify` is the engine's: the line budget, the check that every
crate opts into the workspace lints, the check that the toolchain versions in
the `Makefile` and in `docker/toolchain.Dockerfile` agree and that the pinned
image holds the versions `TOOLCHAIN_HOLDS` names, `cargo deny` over the
licenses, duplicate versions and sources of the dependencies
(`engine/deny.toml`), the check that `THIRD-PARTY-LICENSES` is what
`cargo about` writes from `engine/Cargo.lock` with every NOTICE file of the
dependencies in it, `cargo fmt --check`,
`cargo clippy -D warnings`, the tests at 100% line coverage, the doctests, and
the check that the C ABI library exports exactly the `xlsx_graft_*` functions
its header declares, and nothing else. It prints one PASS/FAIL line; on a failure the
full log is at `.make-logs/last-error.log`. Add `V=1` to see the raw output.

After adding or updating a dependency, run `make engine:lock` and then
`make engine:licenses-write`, and commit `engine/Cargo.lock` and
`THIRD-PARTY-LICENSES`. A dependency whose license is not in the `allow` list
of `engine/deny.toml` fails `make engine:deny`; adding a license to that list
(and to `accepted` in `engine/about.toml`) needs a reason in the pull request.

`make engine:advisories` checks the RustSec security advisories against
`engine/Cargo.lock`. It downloads the advisory database, and its result changes
with the day, not with the commit, so it is not part of `make verify`;
`.github/workflows/advisories.yml` runs it when the lockfile, `engine/deny.toml`
or `mk/engine/licenses.mk` changes, once a week, and by hand. A failed run there
is not a reason to hold back an unrelated change. GitHub sends the failure of a
scheduled run to the person who last edited the schedule, and stops scheduled
runs of a repository with no activity for 60 days.

`make engine:mutants` runs cargo-mutants over the lines of the `.rs` files under
`engine/` that changed between the merge base of `BASE` and `HEAD` and the
working tree (`BASE` defaults to `origin/main`, so `git fetch` first; set
another with `make engine:mutants BASE=<rev>`). Run it by hand once per stage of
a change, after the review comments on its code are addressed and before its
tests are reviewed, so that the review of the tests has the surviving mutants
and the tests added for them; after a later fix to the code, run it on that fix
alone with `BASE=<the commit before the fix>`. A fix that only adds tests has no
mutant of its own: to see that they catch a surviving mutant, run it again with
the `BASE` that found it. What it checks changes with `BASE` and the working
tree, and its time with the size of the change, so it is in neither
`make verify` nor CI. It tests each mutant with the tests of its own crate, then
those left with the tests of the whole workspace, two mutants at a time
(`MUTANTS_JOBS=<n>` for another number). A new `.rs` file fails it until
`git add -N <file>`, so that the diff includes it. Surviving mutants are in
`engine/target/mutants/mutants.out/missed.txt`; add a test that fails on each
one, or explain in the pull request why it cannot (an equivalent mutant, dead
code). The `Error N` in `.make-logs/last-error.log`, not the FAIL line,
says why it failed: 2 a mutant was missed, 3 a mutant timed out, 4 the
baseline of the crates cargo-mutants mutates failed, 1 one of the recipe's own
checks failed (`BASE` is not a commit, an untracked `.rs` file, `MUTANTS_JOBS`
is not a whole number from 1, or the tests of the whole workspace fail or do not
build on an unmutated copy). See `mk/engine/mutants.mk`.

`make sdk:verify:ruby` is the Ruby SDK's, on every supported Ruby (`RUBY_LINES`
in `mk/sdk/ruby.mk`): rubocop, the specs at 100% line coverage, and the gem built,
installed and loaded against the engine library. `LATEST=1` runs it on the
newest Ruby only, `RUBY_VER=<line>` on that one.

`make sdk:verify:python` is the Python SDK's, on every supported Python
(`PYTHON_LINES` in `mk/sdk/python.mk`): ruff, mypy in strict mode, the tests at
100% line coverage, and the wheel built, installed and loaded against the
engine library. `LATEST=1` runs it on the newest Python only,
`PYTHON_VER=<line>` on that one.

`make sdk:verify:dotnet` is the .NET SDK's, on every supported .NET
(`DOTNET_LINES` in `mk/sdk/dotnet.mk`): `dotnet format`, the analyzers with
warnings as errors, the tests at 100% line coverage, and the NuGet package
packed, installed and loaded against the engine library. `LATEST=1` runs it on
the newest .NET only, `DOTNET_VER=<line>` on that one.

`make sdk:verify:jvm` is the Java SDK's, on every supported Java (`JVM_LINES`
in `mk/sdk/jvm.mk`, LTS lines only): Spotless (google-java-format), javac's
lint with warnings as errors, javadoc's doclint, and on that line's JVM the
tests at 100% line coverage and the jar published, installed and loaded
against the engine library. `LATEST=1` runs it on the newest Java only,
`JVM_VER=<line>` on that one.

`make sdk:verify:js` is the JS SDK's, on every supported Node.js (`JS_LINES`
in `mk/sdk/js.mk`): Biome (lint and format), tsc, the tests at 100% line
coverage, and the npm package packed, installed and loaded with `import` and
`require()` against the Node.js addon, which links the engine in. `LATEST=1`
runs it on the newest Node.js only, `JS_VER=<line>` on that one.

`make sdk:verify:php` is the PHP SDK's, on every supported PHP (`PHP_LINES` in
`mk/sdk/php.mk`): php-cs-fixer, PHPStan at level max, `composer validate`, the
tests at 100% line coverage, and the package archived by Composer, installed
and loaded against the engine's CLI, which it runs as a subprocess. `LATEST=1`
runs it on the newest PHP only, `PHP_VER=<line>` on that one.

`make sdk:verify:go` is the Go SDK's, on every supported Go (`GO_LINES` in
`mk/sdk/go.mk`): gofmt, `go vet`, golangci-lint, the tests under the race
detector at 100% statement coverage, and the module copied out as a release
would hold it, required by a module of its own, built and run against the
engine's CLI, which it runs as a subprocess. `LATEST=1` runs it on the newest
Go only, `GO_VER=<line>` on that one.

[docs/sdk.md](docs/sdk.md) has the shape every SDK follows.

CI runs what `make verify` runs, in the same toolchain image, on every pull
request and every push to `main`
([.github/workflows/ci.yml](.github/workflows/ci.yml)). It splits it into
parallel jobs, the engine and one per supported Ruby, Python, .NET, Java,
Node.js, PHP and Go line, which `make ci:matrix` lists, and its `make verify`
check passes only when all of them do. It keeps no second copy of the checks;
it only adds `V=1` for the raw output.

`make help` lists the faster slices (`engine:fmt`, `engine:clippy`,
`engine:test`, `sdk:lint`, `sdk:test:ruby`, `sdk:test:python`,
`sdk:test:dotnet`, `sdk:test:jvm`, `sdk:test:js`, `sdk:test:php`,
`sdk:test:go`, …) and the commands that fix things (`engine:format`,
`sdk:format:jvm`, `sdk:format:js`, `sdk:format:php`, `engine:lock`, `sdk:lock:ruby`,
`sdk:lock:python`, `sdk:lock:dotnet`, `sdk:lock:jvm`, `sdk:lock:js`,
`sdk:lock:php`, `sdk:lock:go`).

The first run pulls the toolchain image (about 1 GB), which already holds
Rust, rustfmt, clippy, `cargo-llvm-cov`, `cargo-about`, `cargo-deny` and
`cargo-mutants`, and downloads the crates into the Docker volume
`xlsx-graft-cargo-cache`; later runs reuse both. The SDK gates also pull their language's base image (`ruby:<version>-slim-bookworm`,
`python:<version>-slim-bookworm`,
`mcr.microsoft.com/dotnet/sdk:<version>-noble`,
`node:<version>-bookworm-slim`, `php:<version>-cli-bookworm`,
`golang:<version>-bookworm`, and for Java the pinned `eclipse-temurin` JDK
that runs its tools) and build a gate image on it from `sdk/<lang>/Dockerfile`
(Ruby's apt packages and locked gems, Python's uv and locked tools, .NET's
locked NuGet packages, Java's line JDK, Gradle and locked dependencies,
JavaScript's pnpm and locked tools, PHP's zip extension, Composer, pcov and
locked tools, and Go's golangci-lint built from its locked module), which is
never published.
Python's image build also pulls the pinned `ghcr.io/astral-sh/uv` image to
copy `uv` from, Java's the pinned `gradle` image to copy Gradle from and the
line's `eclipse-temurin:<version>-jdk-noble` to copy its JDK from, and PHP's
the pinned `composer` image to copy Composer from. Nothing else is installed
or built besides the engine itself, so `make docker:clean:all` is safe at any
time: the next run pulls, downloads and builds again. It removes the SDK gate
images but not the base images or the images they copy from (`uv`, `gradle`,
`composer` and each Java line's `eclipse-temurin`), which other projects may
use. If nothing else does, remove the ones `docker images` lists with
`docker rmi`; the ones it does not list are only in Docker's build cache,
which `docker builder prune` empties (other projects' cache included).

If you ran the checks before the toolchain image, `make docker:clean:all` also
removes the volumes that layout left behind (`xlsx-graft-cargo-<version>`,
`xlsx-graft-rustup-<version>`). The `rust:<version>-slim-bookworm` image it
ran in is only listed, since other projects may use it; remove it with the
`docker rmi` printed next to it if nothing else does.

## Opening a workbook in Excel

Whether Excel opens a workbook without a repair prompt is checked by hand, on
a Mac with Microsoft Excel installed; CI does not run it and `make verify`
does not include it. Run `make excel:check` when you add a workbook to the
tests, or to see what Excel does with a workbook for which the engine reports
a diagnostic:

```sh
make excel:check F='book.xlsx other.xlsx' CELLS='Sheet1!A1:C3' OUT=result.json
```

It opens a copy of each workbook in Excel (never the file itself), records
every dialog Excel shows while opening and closing the copy and the displayed
text of `CELLS`, closes the copy without saving, and writes JSON:
`repair_dialog` is `true` when a dialog Excel showed mentions repair or
recovery. Close every workbook in Excel first, since the check refuses to run
while Excel has any workbook open, and do not open one while it runs.

The terminal or editor that runs it needs two permissions under System
Settings > Privacy & Security: Accessibility, which `scripts/excel-check`
needs to read and click Excel's dialogs through System Events, and
Automation for Microsoft Excel and System Events, which macOS asks for on the
first run. `python3 -I scripts/excel-check --help` lists the options;
`--cells` can be repeated to read more than one range.
