<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * The lines of a write session that the arguments of the call make: the
 * `create` or `open` op that starts the session and the `save` op that ends
 * it. Each is one line of JSON without its line break.
 *
 * @internal
 */
final class SessionLines
{
    /**
     * The `create` op. `default` is left out when it is null, and `rules` when
     * no rule is given.
     *
     * @param array<mixed>|null $default
     * @param array<string, mixed> $rules as {@see self::rules()} returns them
     *
     * @throws \InvalidArgumentException when `$default` or `$rules` cannot be written as JSON
     */
    public static function create(?array $default, array $rules): string
    {
        $written = $default === null ? '' : ',"default":'.OpJson::named($default, '/default');

        return '{"op":"create"'.$written.self::ruled($rules).'}';
    }

    /**
     * The `open` op, with `rules` as in {@see self::create()}.
     *
     * @param array<string, mixed> $rules as {@see self::rules()} returns them
     *
     * @throws \InvalidArgumentException when `$rules` cannot be written as JSON
     */
    public static function open(array $rules): string
    {
        return '{"op":"open"'.self::ruled($rules).'}';
    }

    /** The `save` op, with the dates {@see WriteDate::text()} wrote; it has no `properties` when both are null. */
    public static function save(?string $created, ?string $modified): string
    {
        $dates = array_filter(['created' => $created, 'modified' => $modified], is_string(...));

        return OpJson::line(['op' => 'save'] + ($dates === [] ? [] : ['properties' => $dates]));
    }

    /**
     * The value of `rules` in the first op, without the rules that are null;
     * empty when all are.
     *
     * @param array<mixed>|null $targets
     * @param array<mixed>|null $bestEffort
     * @param array<mixed>|null $allowFunctions
     * @param array<mixed>|null $allowParts
     *
     * @return array<string, mixed>
     *
     * @throws \InvalidArgumentException when an array holds a value that is not a string
     */
    public static function rules(?array $targets, ?array $bestEffort, ?array $allowFunctions, ?array $allowParts, ?string $failOn): array
    {
        $functions = RuleValues::strings('allowFunctions', $allowFunctions);
        $parts = RuleValues::strings('allowParts', $allowParts);

        return array_filter([
            'targets' => RuleValues::strings('targets', $targets),
            'bestEffort' => RuleValues::strings('bestEffort', $bestEffort),
            'functions' => $functions === null ? null : ['allow' => $functions],
            'parts' => $parts === null ? null : ['allow' => $parts],
            'failOn' => $failOn,
        ], static fn(mixed $rule): bool => $rule !== null);
    }

    /** @param array<string, mixed> $rules */
    private static function ruled(array $rules): string
    {
        return $rules === [] ? '' : ',"rules":'.OpJson::line($rules, '/rules');
    }
}
