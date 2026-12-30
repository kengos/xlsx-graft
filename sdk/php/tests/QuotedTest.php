<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\Quoted;

/** Quoted: the form in which a message quotes text this package did not write. */
final class QuotedTest extends TestCase
{
    /** @return iterable<string, array{string, string}> */
    public static function lines(): iterable
    {
        yield 'an empty text' => ['', ''];
        yield 'text with no such character, its spaces kept' => ['  表 a  b/~é😀 ', '  表 a  b/~é😀 '];
        yield 'a run of control characters is one space' => ["a\r\n\t\0b\x7fc\u{85}d", 'a b c d'];
        yield 'an escape of a terminal' => ["a\x1b[31mb", 'a [31mb'];
        yield 'format characters' => ["a\u{202E}b\u{200F}c\u{FEFF}d", 'a b c d'];
        yield 'line and paragraph separators' => ["a\u{2028}b\u{2029}c", 'a b c'];
        yield 'a private-use character and a noncharacter' => ["a\u{E000}b\u{FFFF}c", 'a b c'];
        yield 'a character that is not assigned' => ["a\u{378}b", 'a b'];
        yield 'one at each end' => ["\na\n", ' a '];
        yield 'text that is not UTF-8 keeps its printable ASCII' => ["\xffa ~\xfe\xfd表\nb\x7f", ' a ~ b '];
        yield 'text that is not UTF-8, a run of spaces and of DEL' => ["\xffa  b\x7f\x7f\x7fc", ' a  b c'];
    }

    #[DataProvider('lines')]
    public function testOneLineReplacesWhatWouldNotShowOnOneLine(string $text, string $line): void
    {
        self::assertSame($line, Quoted::oneLine($text));
    }

    public function testCutCountsCharactersAndMarksTheCut(): void
    {
        self::assertSame('', Quoted::cut(''));
        self::assertSame(str_repeat('表', 200), Quoted::cut(str_repeat('表', 200)));
        self::assertSame(str_repeat('表', 200).'...', Quoted::cut(str_repeat('表', 201)));
        self::assertSame(str_repeat('x', 199).'😀...', Quoted::cut(str_repeat('x', 199).'😀é'));
        self::assertSame(str_repeat("\n", 200).'...', Quoted::cut(str_repeat("\n", 201)));
    }

    public function testCutBoundsALineThatIsNotUtf8InBytes(): void
    {
        self::assertSame(str_repeat("\xff", 200), Quoted::cut(str_repeat("\xff", 200)));
        self::assertSame(str_repeat("\xff", 200).'...', Quoted::cut(str_repeat("\xff", 201)));
    }

    public function testOfPutsTheTextOnOneLineAndThenCutsIt(): void
    {
        self::assertSame(' a b ', Quoted::of("\na\x1b\u{2029}b "));
        self::assertSame(str_repeat('表', 199).' ', Quoted::of(str_repeat('表', 199)."\r\n"));
        self::assertSame(' '.str_repeat('表', 199).'...', Quoted::of("\r\n".str_repeat('表', 200)));
        self::assertSame(' '.str_repeat('x', 199).'...', Quoted::of("\xff\xfe".str_repeat('x', 200)));
    }
}
