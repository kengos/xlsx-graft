# frozen_string_literal: true

module XlsxGraft
  # A cell's time of day, with no date: the workbook's wall-clock time, such
  # as 13:45:30.250. Ruby has no type for one, and a {Time} would need a date
  # the workbook never gave. An elapsed time is not one of these: it is a
  # Float of seconds.
  #
  # `hour` is an Integer from 0 to 23, `minute` and `second` from 0 to 59 and
  # `millisecond` from 0 to 999. `new` and `with` raise ArgumentError for any
  # other value.
  TimeOfDay = Data.define(:hour, :minute, :second, :millisecond) do
    # @raise [ArgumentError] for a part missing or unknown, or one that is not
    #   an Integer in its range
    def initialize(**)
      super
      within!(:hour, hour, 23)
      within!(:minute, minute, 59)
      within!(:second, second, 59)
      within!(:millisecond, millisecond, 999)
    end

    private

    def within!(part, value, last)
      return if value.is_a?(Integer) && value.between?(0, last)

      raise ArgumentError, "#{part}: is an Integer from 0 to #{last}, not #{named(value)}"
    end

    # An Integer as it is, or by its number of digits when it has more than
    # 20; any other value by its class.
    def named(value)
      return value.class unless value.is_a?(Integer)

      digits = value.abs.to_s.length
      digits > 20 ? "one of #{digits} digits" : value
    end
  end
end
