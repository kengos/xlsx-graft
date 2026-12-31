# frozen_string_literal: true

require "json"

module XlsxGraft
  class Verifier
    # A policy, or the rules of a call, as the engine takes it: JSON whose
    # keys are camelCase. {Verifier} and {Writer} both use it.
    class Policy
      class << self
        # @param policy [Hash] keys in snake_case or camelCase, those of the
        #   Hashes inside it and inside its Arrays too; the values are left
        #   as they are
        # @return [String] the policy as JSON
        # @raise [ArgumentError] for a policy that is not a Hash, or holds a
        #   value JSON cannot write
        def call(policy)
          unless policy.is_a?(Hash)
            raise ArgumentError, "policy: is a Hash or nil, not #{policy.class}"
          end

          json(camelized(policy))
        end

        # The policy as JSON, once the engine has checked it.
        #
        # @api private
        # @param call [VerifyCall]
        # @param policy [Hash, nil] as {.call} takes it; nil is the engine's
        #   defaults
        # @return [String] the frozen JSON of the policy, `"null"` for nil
        # @raise [PolicyInvalid] when the engine does not take the policy
        # @raise [ArgumentError] as {.call}
        def checked(call, policy)
          return "null" if policy.nil?

          json = self.call(policy)
          result = VerifyReport.call(*call.policy(json))
          raise PolicyInvalid, [*result.error, *result.diagnostics] if result.failure?

          json.freeze
        end

        # The rules of a call, by the engine's names, a rule the caller did
        # not give left out.
        #
        # @api private
        # @return [Hash{String => Object}]
        def rules(targets:, best_effort:, allow_functions:, allow_parts:, fail_on:)
          { "targets" => targets, "bestEffort" => best_effort,
            "functions" => allow_functions && { "allow" => allow_functions },
            "parts" => allow_parts && { "allow" => allow_parts },
            "failOn" => fail_on }.compact
        end

        # JSON.generate, with a value it cannot write the caller's
        # ArgumentError.
        #
        # @return [String]
        def json(value)
          JSON.generate(value)
        rescue JSON::GeneratorError, JSON::NestingError => e
          raise ArgumentError, "the policy or the rules cannot be written as JSON: " \
                               "#{Quoted.of(e.message)}"
        end

        # Recurses as deep as the caller's Hashes and Arrays nest, with no
        # limit of its own.
        #
        # @api private
        def camelized(value)
          case value
          when Hash then value.to_h { |key, item| [camel(key.to_s), camelized(item)] }
          when Array then value.map { |item| camelized(item) }
          else value
          end
        end

        private

        # max_formula_bytes becomes maxFormulaBytes; a camelCase key stays.
        def camel(key)
          key.gsub(/_([a-z\d])/) { Regexp.last_match(1).upcase }
        end
      end
    end
  end
end
