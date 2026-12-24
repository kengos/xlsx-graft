# frozen_string_literal: true

module XlsxGraft
  # One write session's handle: it holds the lines of the session until 64 KiB
  # are held, sends them to the engine in one chunk, and knows whether the
  # engine has ended the session. It keeps the number of the call that wrote
  # each line it holds and, for a line of an op that holds rows, which element
  # of the rows its first row is; after the engine ended the session it keeps
  # both for each line of the chunk it ended in, so the memory it uses does not
  # grow with the number of lines sent.
  #
  # Only the {Writer} closes it; the {WriteSession} the caller gets can only
  # give it lines.
  #
  # The library takes one call at a time on a handle, and Fiddle lets other
  # threads run during a call, so {#line}, {#stopped?}, {#finish} and {#close}
  # run under the handle's own lock. {#number_at} and {#first_item_at} only
  # read what the handle kept when the engine ended the session, and are called
  # after {#finish}. Ruby refuses a Mutex in a signal trap handler, so the four
  # methods raise ThreadError there.
  #
  # @api private
  class WriteHandle
    CHUNK_BYTES = 64 << 10
    private_constant :CHUNK_BYTES

    class << self
      # The most bytes the SDK puts in a line of a row method's op: 64 KiB, or
      # the policy's `maxOpsLineBytes` when the policy's value is smaller (not the
      # engine's limit, which is the policy's value or 1 MiB).
      #
      # @param max [Integer, nil] the policy's `maxOpsLineBytes`; nil when it sets none
      # @return [Integer]
      def line_bytes_within(max)
        [CHUNK_BYTES, max].compact.min
      end
    end

    # @return [Integer] the most bytes a line of an op that holds rows may
    #   have; the caller splits the rows into lines of at most this many bytes
    attr_reader :line_bytes

    # @param call [WriteCall]
    # @param handle [Integer] the address {WriteCall#make} returned
    # @param first [String] the `create` or `open` line, without a line break
    # @param line_bytes [Integer] the most bytes a line of an op that holds rows
    #   may have
    def initialize(call, handle, first, line_bytes: CHUNK_BYTES)
      @call = call
      @handle = handle
      @lock = Mutex.new
      @line_bytes = line_bytes
      empty_held
      @sent = 0
      @ended_numbers = []
      @ended_first_items = []
      @stopped = @finished = @closed = false
      hold(first, nil, nil)
    end

    # Holds a line, and sends the lines held when they are 64 KiB or more.
    # Does nothing when the engine has ended the session.
    #
    # @param json [String] a line without a line break
    # @param number [Integer, nil] the number of the call that wrote it
    # @param first_item [Integer, nil] for a line of an op that holds rows, the
    #   number (from 0) of the element of the call's rows that is the line's
    #   first row
    # @raise [ClosedError] once {#finish} was called or the handle is closed
    def line(json, number: nil, first_item: nil)
      @lock.synchronize do
        check_open
        next if @stopped

        hold(json, number, first_item)
        flush if @buffer.bytesize >= CHUNK_BYTES
      end
    end

    # Sends the lines held, and tells whether the engine has ended the
    # session.
    #
    # @return [Boolean]
    # @raise [ClosedError] once {#finish} was called or the handle is closed
    def stopped?
      @lock.synchronize do
        check_open
        flush
        @stopped
      end
    end

    # @param line [Integer] a line number the engine's diagnostic gives (from
    #   1, the `create` or `open` line being 1)
    # @return [Integer, nil] the number of the call that wrote that line, when
    #   it is a line of the chunk the engine ended the session in and a call
    #   wrote it; nil for any other line
    def number_at(line)
      at(@ended_numbers, line)
    end

    # @param line [Integer] as for {#number_at}
    # @return [Integer, nil] for a line of an op that holds rows in the chunk
    #   the engine ended the session in, the number (from 0) of the element of
    #   the call's rows that is the line's first row; nil for any other line
    def first_item_at(line)
      at(@ended_first_items, line)
    end

    # Sends the `save` line and what is held, and ends the session's lines.
    # Once this method has started, {#line} and {#stopped?} raise
    # {ClosedError}; a call of them on another thread waits until this method
    # returns, then raises. A session the engine ended before gets no `save`
    # line.
    #
    # @param save [String] the `save` line
    # @return [Array(Integer, String, String)] the status, the result's JSON
    #   and the workbook's bytes (nil for a session that wrote a file), or the
    #   status of the first call that was not OK and two nils
    # @raise [ClosedError] when {#finish} was already called or the handle is
    #   closed
    def finish(save)
      @lock.synchronize do
        check_open
        @finished = true
        hold(save, nil, nil) unless @stopped
        flush
        library_result
      end
    end

    # Closes the handle; one closed before {#finish} saves nothing. Does
    # nothing when already closed.
    def close
      @lock.synchronize do
        next if @closed

        @closed = true
        @call.close(@handle)
      end
    end

    private

    def check_open
      raise ClosedError, "the write session has ended" if @closed || @finished
    end

    # Ends the session in the library, and copies out the result and the
    # workbook: what {#finish} returns.
    def library_result
      status = @call.finish(@handle)
      return [status, nil, nil] unless status == StatusDiagnostic::OK

      status, json = @call.result(@handle)
      return [status, nil, nil] unless status == StatusDiagnostic::OK

      status, workbook = @call.workbook(@handle)
      status == StatusDiagnostic::OK ? [status, json, workbook] : [status, nil, nil]
    end

    def hold(json, number, first_item)
      @buffer << json << "\n"
      @numbers << number
      @first_items << first_item
    end

    def at(kept, line)
      index = line - @sent - 1
      kept[index] unless index.negative?
    end

    # Sends the lines held, if any. A status other than OK (the engine ended
    # the session, or panicked) means no more is sent; the numbers of the
    # lines of this chunk are kept.
    def flush
      return if @buffer.empty?

      sent(@call.chunk(@handle, @buffer))
      empty_held
    end

    def empty_held
      @buffer = +""
      @numbers = []
      @first_items = []
    end

    def sent(status)
      if status == StatusDiagnostic::OK
        @sent += @numbers.size
      else
        @stopped = true
        @ended_numbers = @numbers
        @ended_first_items = @first_items
      end
    end
  end
end
