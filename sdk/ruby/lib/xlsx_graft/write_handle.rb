# frozen_string_literal: true

module XlsxGraft
  # One write session's handle: it holds the lines of the session until 64 KiB
  # are held, sends them to the engine in one chunk, and knows whether the
  # engine has ended the session. It keeps the number of the call that wrote
  # each line it holds, and, after the engine ended the session, of each line
  # of the chunk it ended in, so the memory it uses does not grow with the
  # number of lines sent.
  #
  # Only the {Writer} closes it; the {WriteSession} the caller gets can only
  # give it lines.
  #
  # @api private
  class WriteHandle
    CHUNK_BYTES = 64 << 10
    private_constant :CHUNK_BYTES

    # @param call [WriteCall]
    # @param handle [Integer] the address {WriteCall#make} returned
    # @param first [String] the `create` or `open` line, without a line break
    def initialize(call, handle, first)
      @call = call
      @handle = handle
      @buffer = +""
      @numbers = []
      @sent = 0
      @ended_numbers = []
      @stopped = false
      @closed = false
      hold(first, nil)
    end

    # Holds a line, and sends the lines held when they are 64 KiB or more.
    # Does nothing when the engine has ended the session.
    #
    # @param json [String] a line without a line break
    # @param number [Integer, nil] the number of the call that wrote it
    # @raise [ClosedError] once closed
    def line(json, number: nil)
      raise ClosedError, "the write session has ended" if @closed
      return if @stopped

      hold(json, number)
      flush if @buffer.bytesize >= CHUNK_BYTES
    end

    # Sends the lines held, and tells whether the engine has ended the
    # session.
    #
    # @return [Boolean]
    # @raise [ClosedError] once closed
    def stopped?
      raise ClosedError, "the write session has ended" if @closed

      flush
      @stopped
    end

    # @param line [Integer] a line number the engine's diagnostic gives (from
    #   1, the `create` or `open` line being 1)
    # @return [Integer, nil] the number of the call that wrote that line, when
    #   it is a line of the chunk the engine ended the session in and a call
    #   wrote it; nil for any other line
    def number_at(line)
      index = line - @sent - 1
      return if index.negative?

      @ended_numbers[index]
    end

    # Sends the `save` line and what is held, and ends the session's lines.
    #
    # @param save [String] the `save` line
    # @return [Array(Integer, String, String)] the status, the result's JSON
    #   and the workbook's bytes (nil for a session that wrote a file), or the
    #   status of the first call that was not OK and two nils
    # @raise [ClosedError] once closed
    def finish(save)
      line(save)
      flush
      status = @call.finish(@handle)
      return [status, nil, nil] unless status == StatusDiagnostic::OK

      status, json = @call.result(@handle)
      return [status, nil, nil] unless status == StatusDiagnostic::OK

      status, workbook = @call.workbook(@handle)
      status == StatusDiagnostic::OK ? [status, json, workbook] : [status, nil, nil]
    end

    # Closes the handle; one closed before {#finish} saves nothing. Does
    # nothing when already closed.
    def close
      return if @closed

      @closed = true
      @call.close(@handle)
    end

    private

    def hold(json, number)
      @buffer << json << "\n"
      @numbers << number
    end

    # Sends the lines held, if any. A status other than OK (the engine ended
    # the session, or panicked) means no more is sent; the numbers of the
    # lines of this chunk are kept.
    def flush
      return if @buffer.empty?

      sent(@call.chunk(@handle, @buffer))
      @buffer = +""
      @numbers = []
    end

    def sent(status)
      if status == StatusDiagnostic::OK
        @sent += @numbers.size
      else
        @stopped = true
        @ended_numbers = @numbers
      end
    end
  end
end
