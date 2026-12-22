# frozen_string_literal: true

module XlsxGraft
  # The lines of a write session that the writer's keywords make: the `create`
  # or `open` line that starts it and the `save` line that ends it. Each is
  # one line of JSON with no line break.
  #
  # @api private
  class SessionLines
    class << self
      # @param default [Object, nil] the op's `default` (keys in snake_case or
      #   camelCase), written as given; not checked to be a Hash
      # @param rules [Hash] the rules by the engine's names, from
      #   {Verifier::Policy.rules}
      # @return [String]
      # @raise [ArgumentError] for a value JSON cannot write
      def create(default:, rules:)
        line = { "op" => "create" }
        line["default"] = Verifier::Policy.camelized(default) unless default.nil?
        line["rules"] = rules unless rules.empty?
        Verifier::Policy.json(line)
      end

      # @param rules [Hash] as for {.create}
      # @return [String]
      def open(rules:)
        line = { "op" => "open" }
        line["rules"] = rules unless rules.empty?
        Verifier::Policy.json(line)
      end

      # @param created [Time, String, nil] a Time is written in UTC to the
      #   second (`2026-12-15T00:00:00Z`); a String as it is
      # @param modified [Time, String, nil] as `created`
      # @return [String] with no `properties` when neither date is given
      def save(created: nil, modified: nil)
        properties = { "created" => date(created), "modified" => date(modified) }.compact
        line = { "op" => "save" }
        line["properties"] = properties unless properties.empty?
        Verifier::Policy.json(line)
      end

      private

      def date(value)
        value.is_a?(Time) ? value.getutc.strftime("%Y-%m-%dT%H:%M:%SZ") : value
      end
    end
  end
end
