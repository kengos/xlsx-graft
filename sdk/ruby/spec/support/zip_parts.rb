# frozen_string_literal: true

require "zlib"

# Reads the parts of a workbook the engine wrote: the zip's central directory,
# each entry stored or deflated.
module ZipParts
  # @param bytes [String] the workbook
  # @return [Hash{String => String}] the text of each part by its name
  def self.call(bytes)
    bytes = bytes.b
    ending = bytes.rindex([0x06054b50].pack("V"))
    count, _size, offset = bytes[ending + 10, 10].unpack("vVV")
    Array.new(count).to_h do
      method, size, name_size, extra_size, comment_size, local =
        bytes[offset, 46].unpack("x10vx8Vx4vvvx8V")
      name = bytes[offset + 46, name_size]
      offset += 46 + name_size + extra_size + comment_size
      [name.force_encoding(Encoding::UTF_8), data(bytes, local, method, size)]
    end
  end

  def self.data(bytes, local, method, size)
    name_size, extra_size = bytes[local + 26, 4].unpack("vv")
    raw = bytes[local + 30 + name_size + extra_size, size]
    raw = Zlib::Inflate.new(-Zlib::MAX_WBITS).inflate(raw) if method == 8
    raw.force_encoding(Encoding::UTF_8)
  end
end
