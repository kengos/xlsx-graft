# The Java SDK's gate environment: `make sdk:*:jvm` builds and runs this
# image, so nobody needs a JDK or Gradle installed. The build context is
# sdk/jvm.
#
# The image holds two JDKs, Gradle and the locked dependencies in Gradle's
# cache, and nothing else. JDK 25 runs Gradle and the tools (Gradle 9 needs 17
# or newer to run, the formatter 21); the line's JDK runs the tests and loads
# the published jar, so every line is checked on its own JVM. The engine
# library is NOT copied in: the gate mounts the repository at /repo and points
# XLSX_GRAFT_LIBRARY at the library `make engine:capi-lib` built there, so
# changing the engine never rebuilds this image. That library is built on
# bookworm (glibc 2.36); Temurin's images are Ubuntu noble (glibc 2.39), and
# glibc loads a library built against the same or an older glibc. Temurin's
# alpine (musl) would load nothing.
#
# JVM_PATCH and JVM_LINE have no default on purpose. mk/sdk/jvm.mk maps
# JVM_VER (8, 11, …) to the Temurin release, and it is the one place that
# number is written. The tools' JDK and Gradle are pinned here and nowhere
# else; the file's hash is in the image's tag, so bumping them builds a new
# one. Gradle's own image is not the base: its tag moves to a new JDK when it
# is rebuilt.
ARG JVM_PATCH

# Gradle's dependency cache to start the warm step from: empty here, and
# `--build-context gradle-seed=<dir>` replaces it with a directory that holds
# caches/modules-2, which CI keeps in the GitHub Actions cache
# (mk/sdk/jvm.mk, JVM_GRADLE_SEED).
FROM scratch AS gradle-seed
FROM gradle:9.8.2-jdk25-noble AS gradle
FROM eclipse-temurin:${JVM_PATCH}-jdk-noble AS line

# `sdk:lock:jvm` runs this stage alone: it has to write the lockfiles, so it
# cannot resolve from them.
FROM eclipse-temurin:25.0.4.1_1-jdk-noble AS tools
ARG JVM_LINE
COPY --from=gradle /opt/gradle /opt/gradle
COPY --from=line /opt/java/openjdk /opt/jdk-line

# gpg signs the files of the Maven Central bundle (scripts/release/maven-bundle.sh;
# the dry run signs with a key generated for it, deleted when the container
# exits). CI builds this image on every JVM line at once, and once the
# `apt-get update` of all five lines failed at the same time (`docker build -q`
# printed nothing apt-get wrote, so the log did not show why). apt retries a failed download
# up to 10 times rather than its default 3, waiting longer each time (up to
# 30 s between two tries, apt's default), so apt keeps trying for about 3
# minutes before the image build fails.
RUN apt-get -o Acquire::Retries=10 update \
  && apt-get -o Acquire::Retries=10 install -y --no-install-recommends gnupg \
  && rm -rf /var/lib/apt/lists/*

# Nothing a gate runs writes into the mounted checkout, which it would leave
# owned by root: the build directory goes to /tmp (build.gradle.kts), and
# Gradle's cache lives in the image, outside /repo (the mount would hide it).
# A named UTF-8 locale, so neither the JVM nor javadoc falls back to an empty
# one.
ENV PATH=/opt/gradle/bin:${PATH} \
    GRADLE_USER_HOME=/opt/gradle-home \
    XLSX_GRAFT_BUILD_DIR=/tmp/gradle-build \
    XLSX_GRAFT_JVM_HOME=/opt/jdk-line \
    XLSX_GRAFT_JVM_LINE=${JVM_LINE} \
    LANG=C.UTF-8 \
    LC_ALL=C.UTF-8

FROM tools

# Only the files that decide the dependencies. Editing a .java file then never
# re-runs this. STRICT locking (build.gradle.kts): a build file edit the lock
# no longer satisfies (a new dependency, a version above the locked one)
# without `make sdk:lock:jvm` fails here rather than gating on the stale lock.
# A version lowered below the locked one still resolves to the locked one,
# which is what runs.
#
# Resolving the configurations is not enough: the formatter Spotless fetches
# is no configuration, and the test task picks up its launcher only when it
# runs. So every task a gate runs is run once over a throwaway class and its
# test, after which the gate's --offline builds fetch nothing.
#
# Each Gradle run below is run up to three times. CI builds this image on
# every JVM line and in release:dry-run at once, and each image build fetches
# the same dependencies from Maven Central and the Gradle Plugin Portal, which
# can refuse some of the requests (a rate limit, a dropped connection). After
# a failed Gradle run the build waits 20 s, after a second one 60 s, each plus
# 0 to 19 s chosen at random, so CI jobs whose Gradle runs failed at the same
# moment do not run Gradle again at the same moment. The files a failed
# Gradle run downloaded stay in Gradle's cache, so the next run downloads
# only the rest. A Gradle run that fails for another reason (a build file the
# lockfiles no longer satisfy, a failing test) is also run three times, so the
# image build then fails only after 80 to 118 s of waiting.
#
# The retries do not lower how much the six builds ask of Maven Central. Once
# every one of the three Gradle runs of a build, over two minutes, got 429
# from Maven Central (#281), and Sonatype advises caching rather than
# retrying harder. So in CI the warm step starts from the dependency cache an
# earlier CI build of this image copied out (the gradle-seed stage above):
# with the same build files and lockfiles, Gradle then downloads nothing. CI
# keys that cache by the hash in this image's tag (this file, the build files
# and the lockfiles), and a pull request restores only an entry saved on main
# or by an earlier run of the same pull request. Whatever the lockfiles ask
# for and the cache lacks, Gradle downloads.
COPY --from=gradle-seed / /opt/gradle-home/
WORKDIR /warm
COPY settings.gradle.kts build.gradle.kts gradle.properties gradle.lockfile buildscript-gradle.lockfile ./
RUN <<'WARM'
set -eu
retry() {
  attempt=1
  until "$@"; do
    case $attempt in
      1) delay=20 ;;
      2) delay=60 ;;
      *) return 1 ;;
    esac
    delay=$((delay + $(shuf -i 0-19 -n 1)))
    attempt=$((attempt + 1))
    echo "warm: $* failed; attempt $attempt of 3 after $delay s" >&2
    sleep "$delay"
  done
}
mkdir -p src/main/java/warm src/test/java/warm
cat > src/main/java/warm/Warm.java <<'JAVA'
package warm;

/** Exists only so this image build runs every task a gate runs. */
public final class Warm {
  /** A warm class. */
  public Warm() {}

  /**
   * One.
   *
   * @return one
   */
  public int one() {
    return 1;
  }
}
JAVA
cat > src/test/java/warm/WarmTest.java <<'JAVA'
package warm;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

class WarmTest {
  @Test
  void runs() {
    assertEquals(1, new Warm().one());
  }
}
JAVA
retry gradle spotlessCheck compileJava compileTestJava javadoc test jacocoTestCoverageVerification
retry gradle publishToMavenLocal -Dmaven.repo.local=/tmp/warm-repo
cd /
rm -rf /warm /tmp/warm-repo /tmp/gradle-build
WARM

WORKDIR /repo/sdk/jvm
