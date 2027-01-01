<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Writes an op, or an array inside one, as one line of JSON.
 *
 * It goes through the values itself, because json_encode() writes a date, a
 * closure or an ArrayObject as an object without an error, and rounds a float
 * to the digits the ini setting `serialize_precision` gives.
 *
 * @internal
 */
final class OpJson
{
    /** What is wrong with an array that is to be a list array and is none, for {@see self::refused()}. */
    public const NOT_IN_ORDER = 'is an array whose keys are not 0, 1, 2 and so on in order';

    /** The deepest nesting of arrays and objects written, the one {@see VerifierPolicy} takes. */
    private const DEPTH = 512;

    /**
     * @param bool $named whether the arrays are those of named arguments ({@see self::named()})
     * @param string $root the JSON pointer of the array that is written
     */
    private function __construct(private readonly bool $named, private readonly string $root) {}

    /**
     * `$op` with its keys and values unchanged. An empty `$op` is `{}`, and an
     * empty array inside it is `[]`. A stdClass inside it is an object, so an
     * empty object can be written.
     *
     * @param array<mixed> $op
     * @param string $pointer where `$op` is in the line, as a JSON pointer, for the message of the exception
     *
     * @throws \InvalidArgumentException for an object other than a stdClass, a resource, NAN, INF, a string or a
     *                                   key that is not UTF-8, and arrays and objects nested more than 512 deep
     */
    public static function line(array $op, string $pointer = ''): string
    {
        return $op === [] ? '{}' : (new self(false, $pointer))->ofArray($op, $pointer, 1);
    }

    /**
     * `$value`, an array given as a named argument (`default`), with each
     * string key written in camelCase, in the arrays inside it too. An empty
     * array is `{}` at every depth; a caller whose value is a JSON array
     * writes an empty one itself.
     *
     * @param array<mixed> $value
     * @param string $pointer where `$value` is in the line, as a JSON pointer, for the message of the exception
     *
     * @throws \InvalidArgumentException as {@see self::line()} does, and for a stdClass and for two keys of one
     *                                   array that are the same in camelCase
     */
    public static function named(array $value, string $pointer): string
    {
        return (new self(true, $pointer))->ofArray($value, $pointer, 1);
    }

    /**
     * The members of `$value` as {@see self::named()} writes them, each
     * `"key":value`, by their keys in camelCase and in their order, for a
     * caller that adds or replaces one before it joins them. A list array is
     * not checked for, and its keys are written as those of any other array.
     *
     * @param array<mixed> $value
     * @param string $pointer where `$value` is in the line, as a JSON pointer, for the message of the exception
     *
     * @return array<array-key, string>
     *
     * @throws \InvalidArgumentException as {@see self::named()} does
     */
    public static function members(array $value, string $pointer): array
    {
        return (new self(true, $pointer))->membersOf($value, $pointer, 1);
    }

    /**
     * `$value` when it is null, a bool, an int, a finite float or a string
     * that is UTF-8, as JSON; null for any other value. It takes no pointer,
     * so the caller builds one only for a value that needs it.
     */
    public static function plain(mixed $value): ?string
    {
        return match (true) {
            $value === null => 'null',
            is_bool($value) => $value ? 'true' : 'false',
            is_int($value) => (string) $value,
            is_float($value) => self::ofFloat($value),
            is_string($value) => self::ofText($value),
            default => null,
        };
    }

    /**
     * The exception for a float or a string that {@see self::plain()} does not
     * write. Each caller has the arm that throws it, because the other arms of
     * its match return.
     */
    public static function notPlain(float|string $value, string $pointer): \InvalidArgumentException
    {
        return self::refused($pointer, is_float($value) ? 'is '.var_export($value, true).', which JSON has no number for' : 'is a string that is not UTF-8');
    }

    /**
     * The exception for the value at the JSON pointer `$pointer`, `$why` saying
     * what is wrong with it. The pointer holds keys of the caller's data, so
     * the whole of it is quoted ({@see Quoted}); `$why` is written as it is.
     */
    public static function refused(string $pointer, string $why): \InvalidArgumentException
    {
        return new \InvalidArgumentException('the value at "'.Quoted::of($pointer)."\" {$why}");
    }

    /** The JSON pointer of the member `$key` of the value at `$pointer`. */
    public static function pointer(string $pointer, string $key): string
    {
        return $pointer.'/'.strtr($key, ['~' => '~0', '/' => '~1']);
    }

    private function of(mixed $value, string $pointer, int $depth): string
    {
        return self::plain($value) ?? match (true) {
            is_float($value), is_string($value) => throw self::notPlain($value, $pointer),
            is_array($value) => $this->ofArray($value, $pointer, $depth),
            !$this->named && is_object($value) && $value::class === \stdClass::class => $this->ofObject(get_object_vars($value), $pointer, $depth),
            default => throw self::refused($pointer, 'is of the type '.get_debug_type($value).', which this package does not write as JSON'),
        };
    }

    /** @param array<mixed> $array */
    private function ofArray(array $array, string $pointer, int $depth): string
    {
        if ($array !== [] && !array_is_list($array)) {
            return $this->ofObject($array, $pointer, $depth);
        }
        $this->checkDepth($pointer, $depth);
        if ($array === []) {
            return $this->named ? '{}' : '[]';
        }
        $written = [];
        foreach ($array as $i => $value) {
            $written[] = $this->of($value, "{$pointer}/{$i}", $depth + 1);
        }

        return '['.implode(',', $written).']';
    }

    /** @param array<mixed> $members */
    private function ofObject(array $members, string $pointer, int $depth): string
    {
        return '{'.implode(',', $this->membersOf($members, $pointer, $depth)).'}';
    }

    /**
     * @param array<mixed> $members
     *
     * @return array<array-key, string>
     */
    private function membersOf(array $members, string $pointer, int $depth): array
    {
        $this->checkDepth($pointer, $depth);
        $written = [];
        foreach ($members as $key => $value) {
            $key = $this->named ? CamelCase::key((string) $key) : (string) $key;
            $name = self::ofText($key) ?? throw self::refused($pointer, 'has a key that is not UTF-8');
            isset($written[$key]) && throw self::refused($pointer, 'has two keys that are both '.Quoted::of($key).' in camelCase');
            $written[$key] = $name.':'.$this->of($value, self::pointer($pointer, $key), $depth + 1);
        }

        return $written;
    }

    /** `$text` as a JSON string, or null when it is not UTF-8. */
    private static function ofText(string $text): ?string
    {
        $json = json_encode($text, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE);

        return $json === false ? null : $json;
    }

    /**
     * The shortest decimal that reads back as `$value`, with a fraction or an
     * exponent, so 3.0 is not written as an integer. The precision -1 asks
     * for it whatever the ini settings are, and `h` writes a point whatever
     * the locale is. Null for NAN and INF, which JSON has no number for.
     */
    private static function ofFloat(float $value): ?string
    {
        if (!is_finite($value)) {
            return null;
        }
        $digits = sprintf('%.*h', -1, $value);

        return strpbrk($digits, '.e') === false ? "{$digits}.0" : $digits;
    }

    /** The exception names the first key alone: the whole pointer has more than 512 keys. */
    private function checkDepth(string $pointer, int $depth): void
    {
        if ($depth > self::DEPTH) {
            $first = explode('/', substr($pointer, strlen($this->root) + 1), 2)[0];

            throw self::refused("{$this->root}/{$first}", 'nests arrays and objects more than '.self::DEPTH.' deep');
        }
    }
}
