# The benchmark environment: `make bench:compare`, `make bench:cli` and
# `make bench:try` build and run this image, so the host needs no Ruby or
# Python installed. The build context is bench/ (the Dockerfile is given with
# `-f bench/ruby/Dockerfile`), because the image holds the files of both
# languages.
#
# The image holds the Ruby interpreter, the competing xlsx gems, Python 3 with
# the competing xlsx libraries in a virtual environment at /opt/bench-python
# (BENCH_PYTHON is its interpreter) and GNU time (/usr/bin/time -v, which
# reports the peak resident set size), and nothing else. The repository is
# mounted at /repo at run time: the Ruby SDK is loaded from /repo/sdk/ruby/lib,
# the engine library from the path XLSX_GRAFT_LIBRARY names, and the CLI from
# the path XLSX_GRAFT_CLI names. Changing the engine never rebuilds this
# image. The engine library and the CLI are built on bookworm, so this image's
# base is bookworm too (a musl base would load neither).
#
# RUBY_VERSION has no default on purpose. mk/bench.mk takes it from the latest
# line of RUBY_LINES (mk/sdk/ruby.mk), the one place that number is written.
ARG RUBY_VERSION
FROM ruby:${RUBY_VERSION}-slim-bookworm

# build-essential, libffi-dev and zlib1g-dev are for the C extensions of the
# gems (fiddle's, and the libxlsxwriter that fast_excel builds). `time` is GNU
# time, installed at /usr/bin/time. python3 and python3-venv are Debian
# bookworm's Python 3.11, which bench/python's requirements.txt is resolved for
# (mk/bench.mk, `bench:lock`).
RUN apt-get update \
  && apt-get install -y --no-install-recommends build-essential libffi-dev zlib1g-dev time python3 python3-venv \
  && rm -rf /var/lib/apt/lists/*

# Only the files that decide the bundle, outside /repo (the mount would hide
# them). Editing the scripts then never re-runs `bundle install`.
WORKDIR /bench
COPY ruby/Gemfile ruby/Gemfile.lock ./
ENV BUNDLE_GEMFILE=/bench/Gemfile
# `version system`: run the bundler that came with this interpreter rather than
# switch to the lockfile's BUNDLED WITH, as sdk/ruby/Dockerfile does.
RUN bundle config set --global frozen true \
  && bundle config set --global version system \
  && bundle install

# The Python libraries, from requirements.txt, which holds every package with
# its hash (`make bench:lock` writes it): --require-hashes refuses a package
# that is not in it, and --no-deps installs only what it lists.
COPY python/requirements.txt /bench/python/requirements.txt
RUN python3 -m venv /opt/bench-python \
  && /opt/bench-python/bin/pip install --no-cache-dir --no-deps --require-hashes \
    -r /bench/python/requirements.txt
ENV BENCH_PYTHON=/opt/bench-python/bin/python

WORKDIR /repo
