# frozen_string_literal: true

module XlsxGraft
  # Why the last call on this thread that returned XLSX_GRAFT_ERR_IO failed:
  # {Capi} and {WriteCall} read it with their `@functions`. It is kept for the
  # operating system's thread, so both texts are read right after the call that
  # failed (under Ruby's M:N threads a Ruby thread may move between them across
  # calls).
  #
  # @api private
  module FailureReason
    # @return [String] one short line; "" when the thread has had no failure
    def error_message
      failure_text(:error_message)
    end

    # The whole of {#error_message} when that is cut; read right after it.
    #
    # @return [String, nil]
    def error_detail
      text = failure_text(:error_detail)
      text unless text.empty?
    end

    private

    # What `name` lends of the thread's last failure, "" when it lends none.
    def failure_text(name)
      out_ptr = Capi.slot
      out_len = Capi.slot
      status = @functions.fetch(name).call(out_ptr, out_len)
      return +"" unless status == StatusDiagnostic::OK

      Capi.text(Capi.address(out_ptr), Capi.address(out_len))
    end
  end
end
