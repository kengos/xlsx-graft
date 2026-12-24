# frozen_string_literal: true

require "fiddle"

module XlsxGraft
  # The C ABI's write functions (engine/capi/include/xlsx_graft.h, § WRITE).
  # Each method makes one call and returns its status, first when it returns
  # more. What the library lends (the result's JSON, the workbook) is copied
  # out before the method returns. Every String goes to the library as a copy
  # of its own ({Capi::Input}).
  #
  # A write handle takes one call at a time: the caller does not call on one
  # from two threads at once. The handle is an Integer address; 0 is NULL.
  # Holding off interrupts between making a handle and closing it is the
  # caller's.
  #
  # @api private
  class WriteCall
    VOIDP = Fiddle::TYPE_VOIDP
    SIZE_T = Fiddle::TYPE_SIZE_T

    SIGNATURES = {
      write_path: [VOIDP, SIZE_T, VOIDP, SIZE_T, VOIDP, SIZE_T, VOIDP],
      write_bytes: [VOIDP, SIZE_T, VOIDP, SIZE_T, VOIDP],
      write_send: [VOIDP, VOIDP, SIZE_T],
      write_finish: [VOIDP],
      write_result: [VOIDP, VOIDP, VOIDP],
      write_workbook: [VOIDP, VOIDP, VOIDP],
      write_close: [VOIDP],
      error_message: [VOIDP, VOIDP]
    }.freeze

    # @param library [Library]
    # @raise [LibraryNotFound] when the library lacks one of the functions
    def initialize(library)
      @functions = SIGNATURES.to_h do |name, args|
        [name, library.function("xlsx_graft_#{name}", args, Fiddle::TYPE_INT32_T)]
      end.freeze
    end

    # Starts a write session.
    #
    # @param how [Symbol] `:path` or `:bytes`
    # @param input [String] for `:path` the input workbook's path as UTF-8
    #   text, "" for none; for `:bytes` the input workbook's bytes, "" for none
    # @param output [String, nil] for `:path` the output file's path as UTF-8
    #   text; not used for `:bytes`
    # @param options [String] the options JSON, `{"policy": ...}`
    # @return [Array(Integer, Integer)] the status and the handle (0 when the
    #   status is not OK)
    def make(how, input, output, options)
      out = Capi.slot
      status = if how == :path
                 @functions.fetch(:write_path).call(*Capi::Input.call(input, utf8: true),
                                                    *Capi::Input.call(output, utf8: true),
                                                    *Capi::Input.call(options), out)
               else
                 @functions.fetch(:write_bytes).call(*Capi::Input.call(input),
                                                     *Capi::Input.call(options), out)
               end
      [status, status == StatusDiagnostic::OK ? Capi.address(out) : 0]
    end

    # @param handle [Integer]
    # @param bytes [String] the next part of the session's lines
    # @return [Integer] the status: OK, or WRITE_ENDED when the session has
    #   stopped
    def chunk(handle, bytes)
      @functions.fetch(:write_send).call(handle, *Capi::Input.call(bytes))
    end

    # @return [Integer] the status
    def finish(handle)
      @functions.fetch(:write_finish).call(handle)
    end

    # @return [Array(Integer, String), Array(Integer, nil)] the status and the
    #   result's JSON (nil when the status is not OK)
    def result(handle)
      status, address, length = lent(:write_result, handle)
      [status, (Capi.text(address, length) if status == StatusDiagnostic::OK)]
    end

    # @return [Array(Integer, String), Array(Integer, nil)] the status and the
    #   workbook's bytes (BINARY); nil when the status is not OK or the
    #   session has no workbook to lend
    def workbook(handle)
      status, address, length = lent(:write_workbook, handle)
      return [status, nil] if status != StatusDiagnostic::OK || address.zero?

      [status, Fiddle::Pointer.new(address).to_str(length).b]
    end

    # @return [Integer] the status
    def close(handle)
      @functions.fetch(:write_close).call(handle)
    end

    # Why the last call on this thread that returned XLSX_GRAFT_ERR_IO
    # failed; read right after that call, as for {Capi#error_message}.
    #
    # @return [String]
    def error_message
      out_ptr = Capi.slot
      out_len = Capi.slot
      status = @functions.fetch(:error_message).call(out_ptr, out_len)
      return +"" unless status == StatusDiagnostic::OK

      Capi.text(Capi.address(out_ptr), Capi.address(out_len))
    end

    private

    # Calls a function whose last two parameters are a pointer and a length
    # it writes.
    def lent(name, handle)
      out_ptr = Capi.slot
      out_len = Capi.slot
      status = @functions.fetch(name).call(handle, out_ptr, out_len)
      [status, Capi.address(out_ptr), Capi.address(out_len)]
    end
  end
end
