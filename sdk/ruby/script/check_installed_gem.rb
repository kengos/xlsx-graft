# frozen_string_literal: true

# Run by `make sdk:verify:ruby` after it installs the built gem into a
# directory of its own: loads the gem from there, with no bundler and no
# checkout on the load path, checks it reaches the engine, and runs the
# examples of the README's § Writing a workbook with it.
#
#   ruby script/check_installed_gem.rb <gem-dir> <engine/Cargo.toml>

gem_dir, cargo_toml = ARGV
engine = File.read(cargo_toml)[/^version = "([^"]+)"/, 1]

require "tmpdir"
require "xlsx_graft"

README = File.expand_path("../README.md", __dir__)

# The ```ruby blocks of README.md § Writing a workbook, each as its code and
# the line of the README the code starts at. Aborts when the section has a line
# that starts or ends a code block written any other way (indented, ```rb, ~~~),
# whose code would not be run.
def writing_examples
  readme = File.read(README, encoding: "UTF-8")
  section = readme[/^## Writing a workbook\n.*?(?=^## )/m]
  abort "#{README} has no § Writing a workbook" unless section
  blocks = section.scan(/^```ruby\n(.*?)^```$/m).flatten
  fences = section.scan(/^\s*(?:```|~~~)/).size
  abort "§ Writing a workbook has a block that is not ```ruby" unless fences == blocks.size * 2
  blocks.map { |code| [code, readme[0, readme.index(code)].count("\n") + 1] }
end

# A binding with no local variables, so that the README's `result` does not
# overwrite this script's `result`.
def empty_scope
  binding
end

# Aborts unless `result` is successful with no error and no diagnostics, and the
# file `output` exists.
def check_saved(result, output)
  saved = result.success? && result.error.nil? && result.diagnostics.empty?
  abort "the README's example that writes #{output} gave #{result.inspect}" unless saved
  abort "the README's example wrote no #{output}" unless File.file?(output)
end

spec = Gem.loaded_specs.fetch("xlsx_graft")
where = spec.full_gem_path
abort "loaded xlsx_graft from #{where}, not from #{gem_dir}" unless where.start_with?("#{gem_dir}/")

# fiddle loads here whether or not the gem declares it (a default gem on 3.4,
# a bundled one on 4.0), so the declaration is checked by name.
dependencies = spec.runtime_dependencies.map(&:name)
unless dependencies == ["fiddle"]
  abort "xlsx_graft depends at run time on #{dependencies}, not [\"fiddle\"]"
end

result = XlsxGraft.version
abort "XlsxGraft.version failed: #{result.diagnostics.inspect}" unless result.success?
abort "XlsxGraft.version is #{result.value}, the engine is #{engine}" unless result.value == engine

# The shipped engine has the verify functions: an empty workbook is refused
# by a diagnostic, not by a failure of the call.
verified = XlsxGraft::Verifier.new.verify_bytes("")
refused = !verified.success? && verified.error.nil? && !verified.diagnostics.empty?
abort "Verifier#verify_bytes gave #{verified.inspect}" unless refused

# The code is read from the README, so the README and the code that is run are
# always the same.
# The second example opens the workbook the first one wrote, and the second and
# the third use its `writer`, so all run in one scope.
examples = writing_examples
abort "§ Writing a workbook has #{examples.size} examples, not 3" unless examples.size == 3
# This script has loaded the gem, so an example without its `require` would run.
required = examples.first.first.start_with?("require \"xlsx_graft\"\n")
abort "the README's first example does not start with require \"xlsx_graft\"" unless required
Dir.mktmpdir do |dir|
  Dir.chdir(dir) do
    scope = empty_scope
    saved = [%w[result out.xlsx], %w[edited edited.xlsx], %w[reported report.xlsx]]
    saved.zip(examples) do |(name, output), (code, line)|
      scope.eval(code, README, line)
      check_saved(scope.local_variable_get(name), output)
    end
  end
end

puts "installed xlsx_graft #{XlsxGraft::VERSION} from #{where} loads engine #{result.value}"
