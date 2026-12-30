<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Writes the policy a {@see Verifier} or a {@see Writer} is given as the JSON
 * the CLI's `--policy` file holds, whose keys are camelCase (docs/sdk.md §
 * Verifying in an SDK). {@see CamelCase} writes each key.
 *
 * @internal
 */
final class VerifierPolicy
{
    /** The deepest nesting of arrays {@see json_encode()} takes by default. */
    private const DEPTH = 512;

    /**
     * `$policy` as JSON, each string key written in camelCase (`max_entries`
     * as `maxEntries`, a key already in camelCase as it is), in the arrays
     * inside it too; the values and the integer keys stay as they are. An empty
     * `$policy` is `{}`, the empty policy, and an empty array inside it stays `[]`.
     *
     * @param array<mixed> $policy
     *
     * @throws \InvalidArgumentException when `$policy` cannot be written as JSON: a string that is not UTF-8, INF, NAN, or arrays nested more than 512 deep; and for two keys of one array that are the same in camelCase
     */
    public static function json(array $policy): string
    {
        try {
            return $policy === []
                ? '{}'
                : json_encode(self::camelized($policy, 1), JSON_THROW_ON_ERROR | JSON_PRESERVE_ZERO_FRACTION | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE);
        } catch (\JsonException $e) {
            throw new \InvalidArgumentException("the policy cannot be written as JSON: {$e->getMessage()}", 0, $e);
        }
    }

    /**
     * @param array<mixed> $array
     *
     * @return array<mixed>
     *
     * @throws \JsonException when the arrays nest deeper than {@see json_encode()} writes
     * @throws \InvalidArgumentException for two keys of one array that are the same in camelCase
     */
    private static function camelized(array $array, int $depth): array
    {
        $depth > self::DEPTH && throw new \JsonException('Maximum stack depth exceeded');
        $camelized = [];
        foreach ($array as $key => $value) {
            $key = is_string($key) ? CamelCase::key($key) : $key;
            // Not isset(): the value of the first of the two keys can be null.
            array_key_exists($key, $camelized) && throw new \InvalidArgumentException('the policy has two keys that are both '.Quoted::of((string) $key).' in camelCase');
            $camelized[$key] = is_array($value) ? self::camelized($value, $depth + 1) : $value;
        }

        return $camelized;
    }
}
