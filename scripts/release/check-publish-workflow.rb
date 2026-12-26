# frozen_string_literal: true

# Checks that the publish workflow can publish only by hand, only after the
# `release` environment's approval, only with the credentials each job needs, and
# that each job is the one the table JOBS describes. The workflow is the one file
# whose mistakes cannot be undone, and nothing runs it before a release, so what a
# reviewer must see in it is asserted here.
#
#   ruby check-publish-workflow.rb <the repository>
#
# A job that can publish must not compile a dependency, test, or run a downloaded
# tool: that code could use the job's credential. Which programs a shell script
# runs cannot be read from its text, so this script keeps no list of forbidden
# commands. What it guarantees is that the structure of each job (its keys, needs,
# condition, permissions, secrets, steps and the conditions of the steps) and the
# scripts the job runs are the ones in the table JOBS, and that the three steps of
# WHOLE_STEPS are exactly the ones written there. A step or a script added to a job
# fails until the table is changed, and the pull request shows the change.
#
# A line inside any other step, or inside a script of the table, is left to the
# reviewer. The search of the text at SHELL TEXT below guarantees nothing: it finds a
# cargo publish without --no-verify, and pipx, when they are written plainly.
#
# Every failure is printed, then the exit status is 1.

require "yaml"

CHECKOUT = "actions/checkout"
FETCH = "./.github/actions/fetch-packages"
PUBLISHES = "${{ !inputs.dry_run }}"
OIDC = { "contents" => "read", "id-token" => "write" }.freeze
OIDC_AND_PACKAGES = OIDC.merge("actions" => "read").freeze
READ_PACKAGES = { "contents" => "read", "actions" => "read" }.freeze

# registry     the name in the `registries` input that starts the job (none: always)
# needs        the jobs that must pass first
# publishes    whether the job runs in the `release` environment
# steps        in order: the action, or the name of a step that runs a script. A step
#              with a condition is written as [step, condition]
# scripts      the scripts of this repository that the job runs, or that they run
# secrets      the secrets of the `release` environment that the job reads
JOBS = {
  "prepare" => {
    needs: [], permissions: READ_PACKAGES,
    steps: [CHECKOUT, "Expand the registries and check the tag and the artifacts run",
            ["Check that the release environment has a required reviewer", "github.repository_owner == 'kengos'"],
            "actions/download-artifact", "Check the packages"],
    scripts: %w[scripts/check-versions.sh scripts/release/check_packages.py scripts/release/platform.sh]
  },
  "crates-build" => {
    registry: "crates", needs: %w[prepare], permissions: { "contents" => "read" },
    steps: [CHECKOUT, "Install the pinned Rust", "Build every crate that is published"]
  },
  "crates" => {
    registry: "crates", needs: %w[prepare crates-build], publishes: true, permissions: OIDC,
    steps: [CHECKOUT, "Install the pinned Rust", ["rust-lang/crates-io-auth-action", PUBLISHES], "Publish the crates"],
    scripts: %w[scripts/release/publish-crates.sh]
  },
  "rubygems" => {
    registry: "rubygems", needs: %w[prepare], publishes: true, permissions: OIDC_AND_PACKAGES,
    steps: [CHECKOUT, FETCH, ["rubygems/configure-rubygems-credentials", PUBLISHES], "Push the gems"]
  },
  "pypi-check" => {
    registry: "pypi", needs: %w[prepare], permissions: READ_PACKAGES,
    steps: [CHECKOUT, FETCH, "Check the wheels"]
  },
  "pypi" => {
    registry: "pypi", needs: %w[prepare pypi-check], publishes: true, permissions: OIDC_AND_PACKAGES,
    steps: [CHECKOUT, FETCH, ["pypa/gh-action-pypi-publish", PUBLISHES]]
  },
  "npm" => {
    registry: "npm", needs: %w[prepare], publishes: true, permissions: OIDC_AND_PACKAGES,
    steps: [CHECKOUT, FETCH, "actions/setup-node", "Publish to npm (OIDC trusted publishing)"]
  },
  "nuget" => {
    registry: "nuget", needs: %w[prepare], publishes: true, permissions: OIDC_AND_PACKAGES,
    steps: [CHECKOUT, FETCH, ["NuGet/login", PUBLISHES], "Push the nupkg"]
  },
  "maven" => {
    registry: "maven", needs: %w[prepare], publishes: true, permissions: READ_PACKAGES,
    steps: [CHECKOUT, FETCH, "Make the signed bundle, check it and upload it"],
    scripts: %w[scripts/release/dry-run/check_maven.py scripts/release/maven-bundle.sh
                scripts/release/maven-upload.sh scripts/release/platform.sh],
    secrets: %w[CENTRAL_API_TOKEN GPG_PASSPHRASE GPG_PRIVATE_KEY]
  },
  "packagist" => {
    registry: "packagist", needs: %w[prepare], publishes: true, permissions: { "contents" => "read" },
    steps: [CHECKOUT, "Split sdk/php and push it"],
    scripts: %w[scripts/release/split-php.sh], secrets: %w[SPLIT_REPO_TOKEN]
  },
  "go" => {
    registry: "go", needs: %w[prepare], publishes: true, permissions: { "contents" => "read" },
    steps: [CHECKOUT, "Check the tag and ask the proxy for it"]
  },
  "release" => {
    registry: "release", needs: %w[prepare], publishes: true, permissions: { "contents" => "write", "actions" => "read" },
    steps: [CHECKOUT, FETCH, "Make the draft release"]
  }
}.freeze

# Any other key fails: continue-on-error makes a failure a success, container,
# services, shell and defaults change what runs, and env can hand a secret to a job.
WORKFLOW_KEYS = %w[name on permissions concurrency jobs].freeze
JOB_KEYS = %w[name needs if runs-on environment permissions outputs steps].freeze
STEP_KEYS = %w[name id if uses with env run working-directory].freeze

# The steps that the rest of this check depends on, compared as a whole apart from
# the name and the condition, which JOBS holds. Without the first, the `release`
# environment may have no reviewer: GitHub creates an environment that does not
# exist, without one, when a job names it. The other two do what the job that
# publishes must not do with its credential.
WHOLE_STEPS = {
  ["prepare", "Check that the release environment has a required reviewer"] => {
    "env" => { "GH_TOKEN" => "${{ github.token }}", "REPOSITORY" => "${{ github.repository }}" },
    "run" => <<~'SHELL'
      reviewers=$(gh api "repos/$REPOSITORY/environments/release" \
        --jq '[.protection_rules[]? | select(.type == "required_reviewers") | .reviewers[]?] | length') \
        || { echo "cannot read the environment 'release' with the GitHub API; if it does not exist, create it with a required reviewer (docs/release.md)" >&2; exit 1; }
      [ "$reviewers" -gt 0 ] \
        || { echo "the environment 'release' has no required reviewer (docs/release.md)" >&2; exit 1; }
      echo "required reviewers of the release environment: $reviewers"
    SHELL
  },
  ["crates-build", "Build every crate that is published"] => {
    "working-directory" => "engine",
    "run" => "cargo publish --workspace --dry-run --locked"
  },
  ["pypi-check", "Check the wheels"] => {
    "run" => "pipx run twine==7.0.0 check --strict dist/release/packages/python/*.whl"
  }
}.freeze

# The lines with the word cargo that a job that publishes, and the scripts it runs,
# may have. Without --no-verify, cargo publish compiles the crate and its dependencies.
CARGO_LINES = [
  "cargo --version",
  'cargo publish -p "$crate" --locked --no-verify',
  "cargo publish --workspace --dry-run --locked --no-verify"
].freeze

root = ARGV.fetch(0)
problems = []
workflow = YAML.safe_load_file(File.join(root, ".github/workflows/publish.yml"))
# YAML reads the key `on` as true.
workflow["on"] = workflow.delete(true) if workflow.key?(true)
action = YAML.safe_load_file(File.join(root, ".github/actions/fetch-packages/action.yml"))

expect = lambda do |what, actual, expected|
  problems << "#{what}: #{actual.inspect}, not #{expected.inspect}" unless actual == expected
end
known_keys = lambda do |what, hash, keys|
  problems << "#{what} has the keys #{(hash.keys - keys).inspect}, which are not allowed" unless (hash.keys - keys).empty?
end
label = ->(step) { step["uses"]&.sub(/@.*/, "") || step["name"] }

# The lines of a shell script without the comment lines, then a line that ends in a
# backslash joined to the next.
code_lines = lambda do |text|
  text.lines.reject { |line| line.strip.start_with?("#") }.join.gsub(/\\\n\s*/, " ").lines.map(&:strip).reject(&:empty?)
end
script_paths = ->(lines) { lines.join("\n").scan(%r{scripts/[\w./-]+\.(?:sh|py|rb)}).uniq.sort }

# SHELL TEXT: the only two things looked for in the text of a script.
check_text = lambda do |what, lines|
  lines.each do |line|
    if line.match?(/\bcargo\b/) && !CARGO_LINES.include?(line)
      problems << "#{what} holds a credential and has a cargo line that is not one of CARGO_LINES: #{line}"
    end
    problems << "#{what} holds a credential and runs a tool downloaded from a registry: #{line}" if line.match?(/\b(pipx|uvx|npx)\b/)
  end
end

check_step = lambda do |what, step|
  uses = step["uses"]
  if uses && !uses.start_with?("./") && uses !~ %r{\A[\w.-]+/[\w./-]+@\h{40}\z}
    problems << "#{what} uses #{uses}, which is not pinned to a commit"
  end
  problems << "a run step of #{what} interpolates an input or an event field into the shell" if step["run"].to_s.match?(/\$\{\{\s*(inputs|github\.event)/)
  with = step["with"] || {}
  if uses&.start_with?(CHECKOUT)
    expect.call("the checkout of #{what}", with.reject { |key, _| key == "fetch-depth" }, { "persist-credentials" => false })
  elsif uses&.start_with?("actions/setup-node")
    exact = with.keys.sort == %w[node-version package-manager-cache] && with["node-version"].to_s.match?(/\A\d+\.\d+\.\d+\z/) && with["package-manager-cache"] == false
    problems << "#{what} must set node-version to one exact version (x.y.z) and package-manager-cache to false, and nothing else" unless exact
  end
end

known_keys.call("the workflow", workflow, WORKFLOW_KEYS)
expect.call("the triggers", workflow["on"].keys, ["workflow_dispatch"])
expect.call("the default of dry_run", workflow.dig("on", "workflow_dispatch", "inputs", "dry_run", "default"), true)
expect.call("the permissions of the workflow", workflow["permissions"], { "contents" => "read" })
expect.call("cancel-in-progress, which must not stop an upload halfway", workflow.dig("concurrency", "cancel-in-progress"), false)

jobs = workflow.fetch("jobs")
expect.call("the jobs", jobs.keys.sort, JOBS.keys.sort)

jobs.slice(*JOBS.keys).each do |name, job|
  table = JOBS.fetch(name)
  what = "job #{name}"
  steps = job.fetch("steps")
  condition = table[:registry] && "github.repository_owner == 'kengos' && contains(format(' {0} ', needs.prepare.outputs.registries), ' #{table[:registry]} ')"

  known_keys.call(what, job, JOB_KEYS)
  expect.call("the runner of #{what}", job["runs-on"], "ubuntu-24.04")
  expect.call("the environment of #{what}", job["environment"], table[:publishes] ? "release" : nil)
  expect.call("the permissions of #{what}", job["permissions"], table[:permissions])
  expect.call("the needs of #{what}", Array(job["needs"]), table[:needs])
  expect.call("the condition of #{what}", job["if"], condition)
  expect.call("the steps of #{what}", steps.map { |step| step["if"] ? [label.call(step), step["if"]] : label.call(step) }, table[:steps])

  # Each use of the word is one of the secrets of the table, written secrets.<name>.
  text = job.to_yaml
  named = text.scan(/\bsecrets\.(\w+)/i).flatten
  expect.call("the secrets of #{what}", named.uniq.sort, table.fetch(:secrets, []))
  problems << "#{what} uses the secrets context without naming one secret" unless text.scan(/\bsecrets\b/i).size == named.size

  steps.each do |step|
    known_keys.call("a step of #{what}", step, STEP_KEYS)
    check_step.call(what, step)
  end

  # A script that a listed script runs is listed too.
  lines = code_lines.call(steps.map { |step| step["run"].to_s }.join("\n"))
  scripts = table.fetch(:scripts, [])
  if table[:publishes]
    missing, present = scripts.partition { |script| !File.file?(File.join(root, script)) }
    problems << "#{what} lists scripts that do not exist: #{missing.inspect}" unless missing.empty?
    present.each { |script| lines += code_lines.call(File.read(File.join(root, script))) }
    check_text.call(what, lines)
  end
  expect.call("the scripts of #{what}", script_paths.call(lines), scripts.sort)
end

WHOLE_STEPS.each do |(job, name), expected|
  step = (jobs.dig(job, "steps") || []).find { |candidate| candidate["name"] == name }
  expect.call("the step '#{name}' of job #{job}", step&.except("name", "if"), expected)
end

# The composite action runs inside the jobs that publish, so it is held to the same.
action_steps = action.dig("runs", "steps")
expect.call("the steps of fetch-packages", action_steps.map { |step| step["uses"]&.sub(/@.*/, "") || "run" }, ["actions/download-artifact", "run"])
action_steps.each do |step|
  known_keys.call("a step of fetch-packages", step, STEP_KEYS + ["shell"])
  expect.call("the shell of fetch-packages", step["shell"], "bash") if step.key?("run")
  check_step.call("fetch-packages", step)
end
action_lines = code_lines.call(action_steps.map { |step| step["run"].to_s }.join("\n"))
check_text.call("fetch-packages", action_lines)
expect.call("the scripts of fetch-packages", script_paths.call(action_lines), [])

problems.each { |problem| warn "check-publish-workflow: #{problem}" }
puts "check-publish-workflow: #{jobs.size} jobs, #{problems.size} problems"
exit(problems.empty? ? 0 : 1)
