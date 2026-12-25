# frozen_string_literal: true

module XlsxGraft
  # The root of what this gem raises. A call into the engine never raises; it
  # returns a {Result}. What raises is a setup that cannot reach the engine, a
  # policy the engine does not take, a book used after its block, or a write
  # session an exception interrupted. A call made wrongly raises Ruby's own
  # ArgumentError.
  class Error < StandardError; end

  # No engine library could be found or loaded. A configuration mistake, not a
  # failed call, so it is raised rather than returned as a {Result}.
  class LibraryNotFound < Error; end

  # A {Book} or {Sheet} used after the block of {XlsxReader.open} ended,
  # which closed it, or a {WriteSession} used after the block of the {Writer}'s
  # call ended.
  class ClosedError < Error; end

  # An exception (Timeout's, Ctrl-C's) interrupted a {WriteSession} while it
  # held or sent an op, and the block rescued it. The gem cannot tell whether
  # the engine took the op, so the session saves nothing: each op after that
  # raises this, and so does the {Writer}'s call when the block ends. Running
  # the whole write again is safe. `cause` is the exception that interrupted
  # the session (for `Timeout.timeout` without a class, its internal
  # `Timeout::ExitException`).
  class SessionInterrupted < Error; end

  # The policy given to {Verifier.new} is one the engine does not take. A
  # setup mistake, as a missing library is, so it is raised.
  class PolicyInvalid < Error
    # @return [Array<Diagnostic>] the policy_invalid diagnostics, each naming
    #   the key (`args["key"]`, such as `forbid.parts[1].kind`) and why; or
    #   the failure of the check itself
    attr_reader :diagnostics

    # @param diagnostics [Array<Diagnostic>]
    def initialize(diagnostics)
      @diagnostics = diagnostics.freeze
      super("the policy is not valid: #{diagnostics.map(&:message).join("; ")}")
    end
  end
end
