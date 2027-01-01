# frozen_string_literal: true

require "json"
require_relative "write_session/workbook_ops"
require_relative "write_session/content_ops"
require_relative "write_session/table_ops"
require_relative "write_session/link_ops"

module XlsxGraft
  # The book a {Writer} block gets: the session's ops are written on it. It
  # has no way to close or save the session; the writer does when the block
  # ends, and a book used after that raises {ClosedError}.
  #
  # @example
  #   writer.create("out.xlsx") do |book|
  #     book.raw_op({ "op" => "addSheet", "name" => "Sheet1" })
  #     warn "stopped" if book.stopped?
  #   end
  class WriteSession
    include WorkbookOps
    include ContentOps
    include TableOps
    include LinkOps

    # @api private
    def initialize(handle)
      @handle = handle
      @calls = 0
    end

    # Writes one op, a Hash by the engine's names, as one line; the keys are
    # not changed.
    #
    # Every call counts toward the call number of the op, one that raises
    # included. The json gem 2.10 or newer writes a Symbol value as its name;
    # an older json, such as the 2.9.1 that Ruby 3.4 ships, refuses a Symbol
    # value, and raw_op raises ArgumentError.
    #
    # @param operation [Hash] the op, with the engine's names (`{"op" => "addSheet",
    #   "name" => "Sheet1"}`)
    # @return [nil]
    # @raise [ArgumentError] for an op JSON cannot write as it is (a value of
    #   a type JSON has none of, such as a Date or a Set, NaN or Infinity,
    #   text that is not UTF-8, nesting too deep)
    # @raise [ClosedError] once the block has ended
    # @raise [SessionInterrupted] once an exception has interrupted the session
    #   while it held or sent an op, as for every op method
    def raw_op(operation)
      send_line { operation }
    end

    # Whether the engine has ended the session, as it does at the first op
    # that is not valid or is refused. It sends the ops written so far first.
    # Once it is true, an op written sends nothing, and the diagnostics of
    # the Result the writer's call returns say why. It is true too, with nothing
    # sent, once an exception has interrupted the session while it held or sent
    # an op; an op written then raises {SessionInterrupted}, and so does the
    # writer's call when the block ends.
    #
    # @return [Boolean]
    # @raise [ClosedError] once the block has ended
    def stopped?
      @handle.stopped?
    end

    private

    # Adds 1 to the number of calls before the block runs, so a call whose
    # block raises is counted too, then writes the Hash the block returns as
    # one line of JSON.
    def send_line
      number = next_call
      @handle.line(JSON.generate(yield, strict: true), number:)
      nil
    rescue JSON::GeneratorError, JSON::NestingError => e
      raise ArgumentError, "the op cannot be written as JSON: #{Quoted.of(e.message)}"
    end

    # The number of the call being made: how many calls came before it. Adds 1
    # to the count of calls.
    def next_call
      number = @calls
      @calls += 1
      number
    end

    # Writes the line of an op method: the op's name, the values the op needs
    # (a nil is sent as null), and the keys the op may leave out (a nil is not
    # sent; the keyword names and the keys of the Hashes inside are written in
    # camelCase).
    def op(name, required, **optional)
      send_line { { "op" => name, **required, **Verifier::Policy.camelized(optional.compact) } }
    end
  end
end
