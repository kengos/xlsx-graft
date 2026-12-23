# sdk/jvm — the Java SDK's gates and lockfiles (mk/sdk.mk names the values a
# language's file sets and what `sdk_lang` makes of them)

.PHONY: _sdk-image-jvm _sdk-lint-jvm _sdk-lint-jvm-line _sdk-test-jvm \
        _sdk-test-jvm-line _sdk-verify-jvm _sdk-verify-jvm-line sdk\:format\:jvm \
        sdk\:lint\:jvm sdk\:lock\:jvm sdk\:test\:jvm sdk\:verify\:jvm ci\:jvm-image-hash

# The floor first and the latest stable line last: LATEST=1 takes the last and
# sdk:lock:jvm the first. Only LTS lines: a non-LTS line lives six months, so
# it is always within six months of its end (docs/sdk.md). Each line is pinned
# to the Temurin release of the JDK its tests run on, as Docker Hub tags it
# (`_` where the version has `+`). The JDK that runs Gradle and the tools is
# pinned in sdk/jvm/Dockerfile. The base image's Ubuntu layers still move when
# Docker Hub rebuilds the tag.
JVM_LINES := 8 11 17 21 25
JVM_PATCH_8 := 8u504-b01
JVM_PATCH_11 := 11.0.32.1_1
JVM_PATCH_17 := 17.0.20.1_1
JVM_PATCH_21 := 21.0.12.1_1
JVM_PATCH_25 := 25.0.4.1_1
# Command line only (Makefile § knobs).
JVM_VER :=
JVM_IMAGE_INPUTS := $(addprefix sdk/jvm/,Dockerfile settings.gradle.kts build.gradle.kts \
                      gradle.properties gradle.lockfile buildscript-gradle.lockfile)
$(eval $(call sdk_lang,jvm,JVM))

# Writes sdk/jvm/gradle.lockfile and buildscript-gradle.lockfile (the plugins)
# and does NOT go through `quiet`, like engine:lock. It runs on the
# Dockerfile's `tools` stage, the JDKs and Gradle without the dependencies:
# the gate image resolves from the lockfiles, so it cannot be the one that
# writes them. JVM dependencies do not vary by platform, so one lockfile holds
# for x86-64 and arm64. Gradle resolves on the tools' JDK whatever the line;
# the floor only names the stage's line JDK. Whether every line runs on the
# lock is what that line's gate checks.
sdk\:lock\:jvm: override JVM_VER = $(firstword $(JVM_LINES))
sdk\:lock\:jvm: ## Re-resolve sdk/jvm's gradle.lockfile and buildscript-gradle.lockfile after a build file edit (then: git add them)
	@echo "== sdk:lock:jvm (Temurin $(JVM_PATCH)) =="
	@# --progress=plain, not -q, for the reason _sdk-image-jvm gives.
	docker build --progress=plain --target tools --build-arg JVM_PATCH=$(JVM_PATCH) --build-arg JVM_LINE=$(JVM_VER) \
		-t $(JVM_IMAGE)-tools sdk/jvm
	$(GATE_LOCK) docker run --rm --init --label "xlsx-graft.tree=$(CURDIR)" \
		-v "$(CURDIR):/repo" -w /repo/sdk/jvm $(JVM_IMAGE)-tools \
		gradle --project-cache-dir /tmp/gradle-project dependencies --write-locks

# Writes the formatter's fixes into the mounted checkout's sources, as
# engine:format does, and does NOT go through `quiet`. Spotless runs on the
# tools' JDK whatever the line, so the latest names the image.
sdk\:format\:jvm: override JVM_VER = $(lastword $(JVM_LINES))
sdk\:format\:jvm: _sdk-image-jvm ## Apply Spotless (google-java-format) to sdk/jvm's sources (then: git diff)
	$(JVM_IN_DOCKER) '$(JVM_GRADLE) spotlessApply'

# --progress=plain, not -q: with -q BuildKit prints nothing a RUN instruction
# wrote, even when it fails, so when the Dockerfile's RUN that runs Gradle
# once to download the dependencies failed, the log showed no Gradle error.
# docker build's output goes to the gate's log; with V=1, and in the targets
# that are not gates (sdk:format:jvm, release:assemble), to the terminal (in
# CI, the job's log).
#
# JVM_GRADLE_SEED=<dir>, which CI sets in .github/actions/engine-cache, makes
# the warm step start from Gradle's dependency cache in <dir>/caches/modules-2
# rather than from an empty one (sdk/jvm/Dockerfile, the gradle-seed stage).
# After an image build, while no file <dir>.copied exists, the image's
# dependency cache is copied into <dir> and <dir>.copied is written, by which
# CI knows the copy is whole (CI's <dir> is new on each runner). The image's
# dependency cache holds every file <dir> held, since the build started from
# it. Without JVM_GRADLE_SEED the image builds as it always has. The variable
# changes how the image is built, not what a gate checks, so it is a harness
# variable (the Makefile's HARNESS_VARS), and a failed copy prints a warning
# and does not fail the gate. The lock files and gc.properties are deleted
# from the copy, as Gradle's guide to sharing the dependency cache says, so
# the Gradle of the next image build finds no lock or cleanup state that
# another Gradle process wrote.
JVM_GRADLE_SEED ?=

_sdk-image-jvm:
	@echo "== sdk jvm image (Temurin $(JVM_PATCH)) =="
	@$(if $(JVM_GRADLE_SEED),mkdir -p '$(JVM_GRADLE_SEED)/caches')
	@docker build --progress=plain --build-arg JVM_PATCH=$(JVM_PATCH) --build-arg JVM_LINE=$(JVM_VER) \
		$(if $(JVM_GRADLE_SEED),--build-context gradle-seed='$(JVM_GRADLE_SEED)') -t $(JVM_IMAGE) sdk/jvm
	@$(if $(JVM_GRADLE_SEED),[ -e '$(JVM_GRADLE_SEED).copied' ] || { $(JVM_GRADLE_SEED_COPY); } \
		|| echo "warning: the Gradle cache was not copied to $(JVM_GRADLE_SEED); CI saves none" >&2)

# The copy is made once for each <dir>: release:dry-run builds the image three
# times (JVM 8, then JVM 25 twice), and a copy after the first JVM 25 build
# would change <dir>, so the second JVM 25 build would run the warm step
# again. docker cp writes the files as the user make runs as, so CI saves
# them without a chown. The container is removed whether the copy failed or
# not.
JVM_GRADLE_SEED_COPY = cid=$$(docker create --label "xlsx-graft.tree=$(CURDIR)" $(JVM_IMAGE)) \
	&& { docker cp "$$cid:/opt/gradle-home/caches/modules-2" '$(JVM_GRADLE_SEED)/caches/'; code=$$?; \
		docker rm "$$cid" >/dev/null; [ $$code -eq 0 ]; } \
	&& find '$(JVM_GRADLE_SEED)/caches' \( -name '*.lock' -o -name gc.properties \) -type f -delete \
	&& touch '$(JVM_GRADLE_SEED).copied' \
	&& echo "== sdk jvm Gradle cache copied to $(JVM_GRADLE_SEED) ($$(du -sh '$(JVM_GRADLE_SEED)' | cut -f1)) =="

# Not a gate: it checks nothing and prints the hash in the Java SDK image's
# tag, of the files JVM_IMAGE_INPUTS names (they decide the dependencies).
# CI's key for Gradle's dependency cache holds it.
ci\:jvm-image-hash: ## Print the hash of the files that decide the Java SDK image's dependencies (CI's key for Gradle's cache)
	@echo '$(JVM_IMAGE_HASH)'

# Lint, the tests at 100% line coverage, then the jar as a user gets it:
# published from a copy of the checkout into a Maven repository of its own,
# resolved from there (and the image's cache, for JNA) by a build of its own
# (script/check-installed-jar, copied out of the checkout too), and run there
# on the line's JVM.
sdk\:verify\:jvm: ## Verify sdk/jvm on every supported line — Spotless + javac lint + javadoc + JUnit at 100% line coverage + jar publish/install/load (LATEST=1, JVM_VER=<line>)
	@$(call gate,_sdk-verify-jvm,sdk:verify:jvm)

_sdk-verify-jvm: _engine-capi-lib
	@$(call jvm_each,_sdk-verify-jvm-line)

_sdk-verify-jvm-line: _sdk-image-jvm
	@echo "== sdk jvm lint + test (Temurin $(JVM_PATCH)) =="
	$(JVM_IN_DOCKER) '$(JVM_GRADLE) $(JVM_LINT) $(JVM_TEST)'
	@echo "== sdk jvm jar (publish, install, load) (Temurin $(JVM_PATCH)) =="
	$(JVM_IN_DOCKER) 'cp -r /repo/sdk/jvm /tmp/build; \
		cd /tmp/build; \
		XLSX_GRAFT_NOTICE_DIR=/repo gradle --offline publishToMavenLocal -Dmaven.repo.local=/tmp/repo; \
		cp -r /repo/sdk/jvm/script/check-installed-jar /tmp/user; \
		cd /tmp/user; \
		gradle --offline run --args="/tmp/repo /repo/sdk/jvm/gradle.lockfile /repo/engine/Cargo.toml"'

sdk\:test\:jvm: ## sdk/jvm JUnit at 100% line coverage, on every supported line's JVM (LATEST=1, JVM_VER=<line>)
	@$(call gate,_sdk-test-jvm,sdk:test:jvm)

_sdk-test-jvm: _engine-capi-lib
	@$(call jvm_each,_sdk-test-jvm-line)

_sdk-test-jvm-line: _sdk-image-jvm
	@echo "== sdk jvm test (Temurin $(JVM_PATCH)) =="
	$(JVM_IN_DOCKER) '$(JVM_GRADLE) $(JVM_TEST)'

# One Gradle run takes the tasks in the order given and stops at the first red
# one. .gradle/ goes to /tmp, out of the mounted checkout.
JVM_GRADLE := gradle --offline --project-cache-dir /tmp/gradle-project
JVM_LINT := spotlessCheck compileJava compileTestJava javadoc
JVM_TEST := test jacocoTestCoverageVerification

# No engine library needed, so no capi-lib: lint runs without a Rust build.
# Every lint task runs on the tools' JDK, so each line lints the same; it runs
# per line all the same, as every language's lint does.
sdk\:lint\:jvm: ## sdk/jvm Spotless (google-java-format), javac -Xlint:all -Werror and javadoc doclint, on every supported line (LATEST=1, JVM_VER=<line>)
	@$(call gate,_sdk-lint-jvm,sdk:lint:jvm)

_sdk-lint-jvm:
	@$(call jvm_each,_sdk-lint-jvm-line)

_sdk-lint-jvm-line: _sdk-image-jvm
	@echo "== sdk jvm lint (Temurin $(JVM_PATCH)) =="
	$(JVM_IN_DOCKER) '$(JVM_GRADLE) $(JVM_LINT)'
