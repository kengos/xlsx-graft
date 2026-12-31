<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\Tests\Support\Engine;
use XlsxGraft\WriteSession;

/**
 * That the op methods of a session are the ops of the engine's
 * `write-ops-schema` page, each with the op's keys as its arguments: an op or a
 * key the engine adds fails here until the session has it, or the op is listed
 * as one without a method.
 */
final class WriteSessionSchemaTest extends TestCase
{
    /** The ops the package sends itself. */
    private const SENT_BY_THE_PACKAGE = ['create', 'open', 'save'];

    /** The ops of the engine that have no method of the session yet: `rawOp` sends them. */
    private const WITHOUT_A_METHOD = ['addTable', 'autoFilter'];

    /** The public methods that are no op of the same name. */
    private const NO_OP = ['__construct', 'rawOp', 'stopped', 'styleCell'];

    /** The ops whose arguments are not the op's keys in their order. */
    private const OF_THEIR_OWN = ['rows', 'appendRows', 'replaceRows', 'cell'];

    public function testThereIsOneMethodForEachOp(): void
    {
        $all = array_keys(self::schema());
        self::assertSame([], array_diff(self::WITHOUT_A_METHOD, $all));
        $ops = array_values(array_diff($all, self::SENT_BY_THE_PACKAGE, self::WITHOUT_A_METHOD));
        $methods = array_map(static fn(\ReflectionMethod $method): string => $method->name, (new \ReflectionClass(WriteSession::class))->getMethods(\ReflectionMethod::IS_PUBLIC));
        $methods = array_values(array_diff($methods, self::NO_OP));
        sort($ops);
        sort($methods);

        self::assertSame($ops, $methods);
    }

    public function testTheArgumentsOfAMethodAreTheKeysOfItsOp(): void
    {
        $expected = $actual = [];
        foreach (self::schema() as $op => $keys) {
            if (!in_array($op, [...self::SENT_BY_THE_PACKAGE, ...self::OF_THEIR_OWN, ...self::WITHOUT_A_METHOD], true)) {
                $expected[$op] = $keys;
                $actual[$op] = self::parameters($op);
            }
        }

        self::assertCount(16, $expected);
        self::assertSame($expected, $actual);
    }

    public function testTheArgumentsOfTheRowMethodsAndOfTheCellMethods(): void
    {
        $rows = ['sheet' => true, 'rows' => true, 'columns' => false];
        $sorted = $rows;
        ksort($sorted);
        foreach (['rows', 'appendRows', 'replaceRows'] as $op) {
            self::assertSame($rows, self::parameters($op));
            // The schema has `columns` before `rows`; an argument that may be left out comes last.
            $keys = self::schema()[$op];
            ksort($keys);
            self::assertSame($sorted, $keys);
        }
        // The schema gives the other keys of a cell, `value` and `style` among them, in another place.
        self::assertSame(['sheet' => true, 'at' => true, 'replaceFormat' => false], self::schema()['cell']);
        self::assertSame(['sheet' => true, 'at' => true, 'value' => true, 'style' => false, 'replaceFormat' => false], self::parameters('cell'));
        self::assertSame(['sheet' => true, 'at' => true, 'style' => true, 'replaceFormat' => false], self::parameters('styleCell'));
    }

    /** @return array<string, bool> the arguments of the method `$name` in their order, and whether each is required */
    private static function parameters(string $name): array
    {
        $parameters = [];
        foreach ((new \ReflectionMethod(WriteSession::class, $name))->getParameters() as $parameter) {
            $parameters[$parameter->getName()] = !$parameter->isOptional();
        }

        return $parameters;
    }

    /** @return array<string, array<string, bool>> the keys of each op but `op` in their order, and whether each is required */
    private static function schema(): array
    {
        /** @var array{allOf: list<array{if: array{properties: array{op: array{const: string}}}, then: array{'$ref': string}}>, '$defs': array<string, array{properties?: array<string, mixed>, required?: list<string>}>} $schema */
        $schema = json_decode((string) file_get_contents(Engine::PACKAGE_ROOT.'/../../engine/reference/pages/write-ops-schema.json'), true, flags: JSON_THROW_ON_ERROR);
        $ops = [];
        foreach ($schema['allOf'] as $rule) {
            $definition = $schema['$defs'][substr($rule['then']['$ref'], strlen('#/$defs/'))];
            $keys = [];
            foreach (array_keys($definition['properties'] ?? []) as $key) {
                $keys[$key] = in_array($key, $definition['required'] ?? [], true);
            }
            unset($keys['op']);
            $ops[$rule['if']['properties']['op']['const']] = $keys;
        }

        return $ops;
    }
}
