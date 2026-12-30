# frozen_string_literal: true

module XlsxGraft
  # Writes workbooks through the C ABI: a session that creates a workbook or
  # opens one, takes the ops the caller writes in a block, and saves it, under
  # the host's policy (given to {#initialize}, and checked there) and the
  # rules of the caller (given to each call).
  #
  # A writer does not change once it is made, so one may be shared by any
  # number of threads, each making sessions of its own.
  #
  # @example
  #   writer = XlsxGraft::Writer.new
  #   result = writer.create("out.xlsx", created: Time.utc(2026, 12, 15)) do |book|
  #     book.raw_op({ "op" => "addSheet", "name" => "Sheet1" })
  #     book.raw_op({ "op" => "rows", "sheet" => "Sheet1", "rows" => [{ "cells" => ["a", 1] }] })
  #   end
  #   result.diagnostics.each { |d| warn "#{d.severity} #{d.code}: #{d.message}" }
  #   warn result.error.message if result.error
  class Writer
    # @param policy [Hash, nil] the host's policy, as for {Verifier#initialize}
    # @param library [String, nil] the engine library's path, used when
    #   XLSX_GRAFT_LIBRARY is not set
    # @raise [PolicyInvalid] when the engine does not take the policy
    # @raise [ArgumentError] when the policy is not a Hash or holds a value JSON
    #   cannot write
    # @raise [LibraryNotFound] when no engine library is found
    def initialize(policy: nil, library: nil)
      library = Library.open(path: library)
      @call = WriteCall.new(library)
      @options = %({"policy":#{Verifier::Policy.checked(VerifyCall.new(library), policy)}})
      @line_bytes = WriteHandle.line_bytes_within(max_ops_line_bytes(policy))
      freeze
    end

    # Creates a workbook from the engine's built-in blank one, writes the ops
    # the block gives and saves it to the file at `output`, replaced whole or
    # not at all.
    #
    # The block ends the session however it ends: when it returns, the
    # session is saved (its last op is `save`, made from `created:` and
    # `modified:`); when it raises, or leaves with `break`, `return` or
    # `throw`, nothing is saved, and the exception or the value is the
    # caller's. When the block returns after it rescued an exception that
    # interrupted the session (`Timeout`'s, Ctrl-C's), nothing is saved and
    # {SessionInterrupted} is raised.
    #
    # @param output [String, #to_path] a UTF-8 path
    # @param default [Hash, nil] the `default` of the `create` op
    #   (`{ font: { name: "Yu Gothic", size: 11 }, row_height: 20 }`); keys in
    #   snake_case or camelCase, values as they are
    # @param created [Time, String, nil] the workbook's created date: a Time
    #   is written in UTC to the second, a String as it is
    # @param modified [Time, String, nil] its modified date; as `created`
    # @param targets [Array<String>, nil] as for {Verifier#verify}
    # @param best_effort [Array<String>, nil] as for {Verifier#verify}
    # @param allow_functions [Array<String>, nil] as for {Verifier#verify}
    # @param allow_parts [Array<String>, nil] as for {Verifier#verify}
    # @param fail_on [String, Symbol, nil] as for {Verifier#verify}
    # @yieldparam book [WriteSession]
    # @return [Result] successful when the engine's `ok` is true; the
    #   diagnostics are the engine's. Its value is a {WriteOutput}, also when
    #   the result fails; it is nil only when the engine gave no result JSON
    #   the SDK could read (a status other than OK, JSON it cannot read, or a
    #   session whose handle could not be made, the block then not called). It
    #   fails with `error` set when the session's handle could not be made
    #   (`io`) or the host or the engine failed, and without when an op was not
    #   valid or the workbook did not verify: then no file is written and the
    #   diagnostics say why. A block that left with `break` returns its own
    #   value instead.
    # @raise [ArgumentError] without a block, for an `output` that is not
    #   UTF-8, or a value JSON cannot write
    # @raise [SessionInterrupted] when the block rescued an exception that came
    #   while the session held or sent an op, and then returned
    # @raise [LibraryNotFound] when no engine library is found
    # @raise [Error] when the engine refuses the call with
    #   XLSX_GRAFT_ERR_INVALID_ARG, a bug of this gem
    def create(output, default: nil, created: nil, modified: nil, targets: nil, best_effort: nil,
               allow_functions: nil, allow_parts: nil, fail_on: nil, &)
      rules = Verifier::Policy.rules(targets:, best_effort:, allow_functions:, allow_parts:,
                                     fail_on:)
      session(:path, "", utf8(output), SessionLines.create(default:, rules:),
              SessionLines.save(created:, modified:), &)
    end

    # As {#create}, the workbook being returned in memory: the `workbook` of
    # the value of the result is its bytes (BINARY).
    def create_bytes(default: nil, created: nil, modified: nil, targets: nil, best_effort: nil,
                     allow_functions: nil, allow_parts: nil, fail_on: nil, &)
      rules = Verifier::Policy.rules(targets:, best_effort:, allow_functions:, allow_parts:,
                                     fail_on:)
      session(:bytes, "", nil, SessionLines.create(default:, rules:),
              SessionLines.save(created:, modified:), &)
    end

    # Opens the workbook at `input`, writes the ops the block gives and saves
    # it to the file at `output` (as {#create}). The workbook keeps its
    # created date; `modified:` sets its modified date.
    #
    # @param input [String, #to_path] a UTF-8 path
    # @param output [String, #to_path] a UTF-8 path
    # @param modified [Time, String, nil] as for {#create}
    # @return [Result] as {#create}; a file that cannot be read is an `io`
    #   `error`
    # @raise [ArgumentError] as {#create}, and for an `input` that is not UTF-8
    def open(input, output, modified: nil, targets: nil, best_effort: nil, allow_functions: nil,
             allow_parts: nil, fail_on: nil, &)
      rules = Verifier::Policy.rules(targets:, best_effort:, allow_functions:, allow_parts:,
                                     fail_on:)
      session(:path, utf8(input), utf8(output), SessionLines.open(rules:),
              SessionLines.save(modified:), &)
    end

    # As {#open}, the workbook being the bytes of `data`, which this gem
    # copies, and the workbook written being returned in memory (as
    # {#create_bytes}).
    #
    # @param data [String]
    def open_bytes(data, modified: nil, targets: nil, best_effort: nil, allow_functions: nil,
                   allow_parts: nil, fail_on: nil, &)
      rules = Verifier::Policy.rules(targets:, best_effort:, allow_functions:, allow_parts:,
                                     fail_on:)
      session(:bytes, data, nil, SessionLines.open(rules:), SessionLines.save(modified:), &)
    end

    private

    # As {XlsxReader.opened} does, the block runs with the interrupt mask of
    # the caller's thread; only {WriteCall#make}, making the {WriteHandle}
    # that keeps the handle, and {WriteHandle#close} run with interrupts
    # deferred. Kept in one method: the handle has to be in a variable the
    # ensure sees.
    def session(how, input, output, first, save, &) # rubocop:disable Metrics/MethodLength
      raise ArgumentError, "a block is required: the session is closed when it ends" unless
        block_given?

      handle = nil
      begin
        refusal = Thread.handle_interrupt(Object => :never) do
          status, address = @call.make(how, input, output, @options)
          if status == StatusDiagnostic::OK
            handle = WriteHandle.new(@call, address, first, line_bytes: @line_bytes)
          end
          refused(status) unless handle
        end
        return refusal unless handle

        yield WriteSession.new(handle)
        report = WriteReport.call(*handle.finish(save), handle)
      ensure
        Thread.handle_interrupt(Object => :never) { handle.close } if handle
      end
      report
    end

    # The policy's `maxOpsLineBytes`, which the engine has already checked.
    def max_ops_line_bytes(policy)
      policy && Verifier::Policy.camelized(policy)["maxOpsLineBytes"]
    end

    def refused(status)
      raise Error, ReportErrors.bug(status) if status == StatusDiagnostic::INVALID_ARG

      message = @call.error_message if status == StatusDiagnostic::IO
      Result.failure([], error: StatusDiagnostic.call(status, message:))
    end

    def utf8(path)
      PathInput.utf8(File.path(path)) ||
        raise(ArgumentError, "#{Quoted.of(path.inspect)} is not UTF-8")
    end
  end
end
