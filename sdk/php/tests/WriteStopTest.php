<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\Diagnostic;
use XlsxGraft\LineOrigin;
use XlsxGraft\Tests\Support\SameValue;
use XlsxGraft\WriteOutputStop;
use XlsxGraft\WriteStop;

/** Which call of `build`, and which of its rows, the diagnostics of a result say the engine stopped at. */
final class WriteStopTest extends TestCase
{
    use SameValue;

    /** @var list<int> the lines asked for */
    private array $asked = [];

    public function testTheStopIsTheCallThatWroteTheLineOfAnErrorThatFollowsAWarning(): void
    {
        $diagnostics = [self::diagnostic('warn', ['line' => 2]), self::diagnostic('error', ['line' => 4])];

        self::assertSameValue(new WriteOutputStop(6, null), WriteStop::of($diagnostics, $this->originAt(6)));
        self::assertSame([4], $this->asked);
    }

    public function testTheFirstOfTwoErrorsIsTheOneThatCounts(): void
    {
        $diagnostics = [self::diagnostic('error', ['line' => 4]), self::diagnostic('error', ['line' => 5])];

        self::assertSameValue(new WriteOutputStop(0, null), WriteStop::of($diagnostics, $this->originAt(0)));
        self::assertSame([4], $this->asked);
    }

    public function testThereIsNoStopWithoutAnError(): void
    {
        self::assertNull(WriteStop::of([], $this->originAt(0)));
        self::assertNull(WriteStop::of([self::diagnostic('warn', ['line' => 2]), self::diagnostic('notice', ['line' => 3])], $this->originAt(0)));
        self::assertSame([], $this->asked);
    }

    public function testThereIsNoStopWhenTheFirstErrorHasNoLine(): void
    {
        $diagnostics = [self::diagnostic('error', []), self::diagnostic('error', ['line' => 5])];

        self::assertNull(WriteStop::of($diagnostics, $this->originAt(0)));
        self::assertNull(WriteStop::of([self::diagnostic('error', ['line' => '5'])], $this->originAt(0)));
        self::assertSame([], $this->asked);
    }

    public function testThereIsNoStopForALineThatNoCallWrote(): void
    {
        self::assertNull(WriteStop::of([self::diagnostic('error', ['line' => 1])], $this->originAt(null)));
        self::assertSame([1], $this->asked);
    }

    public function testThereIsNoStopForALineThatIsNotInTheSendTheSessionStoppedIn(): void
    {
        self::assertNull(WriteStop::of([self::diagnostic('error', ['line' => 1, 'pointer' => '/rows/3'])], static fn(int $line): ?LineOrigin => null));
    }

    /** @return iterable<string, array{mixed, int|null}> the pointer, and the item in a line whose first row is the element 100 */
    public static function pointers(): iterable
    {
        yield 'a row' => ['/rows/3', 103];
        yield 'a cell' => ['/rows/3/cells/0', 103];
        yield 'the first row' => ['/rows/0', 100];
        yield 'a number of more digits' => ['/rows/1082/cells/0', 1182];
        yield 'a number that starts with 0' => ['/rows/03', 103];
        yield 'a line break under a row' => ["/rows/3/a\nb", 103];
        yield 'a line break after the number' => ["/rows/3\n", null];
        yield 'a letter after the number' => ['/rows/3x', null];
        yield 'no number' => ['/rows/x', null];
        yield 'an empty number' => ['/rows/', null];
        yield 'the rows' => ['/rows', null];
        yield 'another key' => ['/rowsx/3', null];
        yield 'rows under another key' => ['/x/rows/3', null];
        yield 'columns' => ['/columns/0', null];
        yield 'the whole op' => ['', null];
        yield 'the last number an int holds' => ['/rows/9223372036854775707', 9223372036854775807];
        yield 'a number whose item no int holds' => ['/rows/9223372036854775708', null];
        yield 'a number that no int holds' => ['/rows/99999999999999999999', null];
        yield 'no pointer' => [null, null];
        yield 'a pointer that is no string' => [3, null];
    }

    #[DataProvider('pointers')]
    public function testTheItemIsTheElementTheLineStartsAtPlusTheRowOfThePointer(mixed $pointer, ?int $item): void
    {
        $diagnostics = [self::diagnostic('error', ['line' => 4, 'pointer' => $pointer])];

        self::assertSameValue(new WriteOutputStop(6, $item), WriteStop::of($diagnostics, $this->originAt(6, 100)));
        self::assertSameValue(new WriteOutputStop(6, null), WriteStop::of($diagnostics, $this->originAt(6)));
    }

    public function testANumberThatNoIntHoldsIsNoItemAlsoInTheFirstLineOfTheRows(): void
    {
        $diagnostics = [self::diagnostic('error', ['line' => 4, 'pointer' => '/rows/99999999999999999999'])];

        self::assertSameValue(new WriteOutputStop(6, null), WriteStop::of($diagnostics, $this->originAt(6, 0)));
    }

    /** @return callable(int): LineOrigin an `originAt` that answers a line the call `$call` wrote and keeps the lines asked for */
    private function originAt(?int $call, ?int $firstItem = null): callable
    {
        return function (int $line) use ($call, $firstItem): LineOrigin {
            $this->asked[] = $line;

            return new LineOrigin($call, $firstItem);
        };
    }

    /** @param array<mixed> $location */
    private static function diagnostic(string $severity, array $location): Diagnostic
    {
        return new Diagnostic('c', 'm', $severity, [], $location);
    }
}
