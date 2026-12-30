<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use XlsxGraft\ClosedException;
use XlsxGraft\Tests\Support\Refusal;
use XlsxGraft\Tests\Support\WriteCli;
use XlsxGraft\WriteSession;

/**
 * The line each method of a session sends for an op on the workbook or on the
 * shape of a sheet, seen by a CLI that records it.
 */
final class WriteSessionOpsTest extends TestCase
{
    use Refusal;

    /** @return iterable<string, array{callable(WriteSession): void, string}> */
    public static function ops(): iterable
    {
        yield 'addSheet' => [static fn(WriteSession $book) => $book->addSheet('S'), '{"op":"addSheet","name":"S"}'];
        yield 'addSheet with a position' => [static fn(WriteSession $book) => $book->addSheet('S', position: 2), '{"op":"addSheet","name":"S","position":2}'];
        yield 'addSheet at 0, which is sent as it is' => [static fn(WriteSession $book) => $book->addSheet('S', position: 0), '{"op":"addSheet","name":"S","position":0}'];
        yield 'addSheet at -1, which is sent as it is' => [static fn(WriteSession $book) => $book->addSheet('S', position: -1), '{"op":"addSheet","name":"S","position":-1}'];
        yield 'renameSheet' => [static fn(WriteSession $book) => $book->renameSheet('S', 'T'), '{"op":"renameSheet","sheet":"S","name":"T"}'];
        yield 'deleteSheet' => [static fn(WriteSession $book) => $book->deleteSheet('S'), '{"op":"deleteSheet","sheet":"S"}'];
        yield 'moveSheet' => [static fn(WriteSession $book) => $book->moveSheet('S', 3), '{"op":"moveSheet","sheet":"S","position":3}'];
        yield 'setSheetState' => [static fn(WriteSession $book) => $book->setSheetState('S', 'very_hidden'), '{"op":"setSheetState","sheet":"S","state":"very_hidden"}'];
        yield 'setSheetState with a state in another spelling, which is sent as it is' => [static fn(WriteSession $book) => $book->setSheetState('S', ' Very_Hidden '), '{"op":"setSheetState","sheet":"S","state":" Very_Hidden "}'];
        yield 'activateSheet' => [static fn(WriteSession $book) => $book->activateSheet('S'), '{"op":"activateSheet","sheet":"S"}'];
        yield 'setDefinedName' => [static fn(WriteSession $book) => $book->setDefinedName('N', 'S!$A$1'), '{"op":"setDefinedName","name":"N","formula":"S!$A$1"}'];
        yield 'setDefinedName with a scope' => [static fn(WriteSession $book) => $book->setDefinedName('N', 'S!$A$1', scope: 'S'), '{"op":"setDefinedName","name":"N","formula":"S!$A$1","scope":"S"}'];
        yield 'removeDefinedName' => [static fn(WriteSession $book) => $book->removeDefinedName('N'), '{"op":"removeDefinedName","name":"N"}'];
        yield 'removeDefinedName with a scope' => [static fn(WriteSession $book) => $book->removeDefinedName('N', scope: 'S'), '{"op":"removeDefinedName","name":"N","scope":"S"}'];
        yield 'style' => [static fn(WriteSession $book) => $book->style('N'), '{"op":"style","name":"N"}'];
        yield 'style with every group, its keys in either spelling' => [
            static fn(WriteSession $book) => $book->style(
                'N',
                font: ['bold' => true, 'size' => 11, 'vertical_align' => 'baseline', 'color' => ['theme' => 1, 'tint' => 0.5]],
                fill: ['pattern' => 'solid', 'foreground' => '#DDEBF7'],
                border: ['left' => ['style' => 'thin'], 'diagonal_up' => false],
                numberFormat: '0.00',
                alignment: ['wrapText' => true, 'text_rotation' => 90],
                protection: ['locked' => false],
            ),
            '{"op":"style","name":"N","font":{"bold":true,"size":11,"verticalAlign":"baseline","color":{"theme":1,"tint":0.5}},"fill":{"pattern":"solid","foreground":"#DDEBF7"},"border":{"left":{"style":"thin"},"diagonalUp":false},"numberFormat":"0.00","alignment":{"wrapText":true,"textRotation":90},"protection":{"locked":false}}',
        ];
        yield 'style with empty groups, which are sent' => [
            static fn(WriteSession $book) => $book->style('N', font: [], border: ['left' => []], numberFormat: ''),
            '{"op":"style","name":"N","font":{},"border":{"left":{}},"numberFormat":""}',
        ];
        yield 'merge' => [static fn(WriteSession $book) => $book->merge('S', 'A1:B2'), '{"op":"merge","sheet":"S","range":"A1:B2"}'];
        yield 'merge with clearValues' => [static fn(WriteSession $book) => $book->merge('S', 'A1:B2', clearValues: true), '{"op":"merge","sheet":"S","range":"A1:B2","clearValues":true}'];
        yield 'merge with a false clearValues, which is sent' => [static fn(WriteSession $book) => $book->merge('S', 'A1:B2', clearValues: false), '{"op":"merge","sheet":"S","range":"A1:B2","clearValues":false}'];
        yield 'unmerge' => [static fn(WriteSession $book) => $book->unmerge('S', 'A1:B2'), '{"op":"unmerge","sheet":"S","range":"A1:B2"}'];
        yield 'columnWidth' => [static fn(WriteSession $book) => $book->columnWidth('S', 'B:D', 12.5), '{"op":"columnWidth","sheet":"S","columns":"B:D","width":12.5}'];
        yield 'columnWidth of null, which is sent' => [static fn(WriteSession $book) => $book->columnWidth('S', 'B', null), '{"op":"columnWidth","sheet":"S","columns":"B","width":null}'];
        yield 'rowHeight' => [static fn(WriteSession $book) => $book->rowHeight('S', 4, 30), '{"op":"rowHeight","sheet":"S","row":4,"height":30}'];
        yield 'rowHeight of null, which is sent' => [static fn(WriteSession $book) => $book->rowHeight('S', 4, null), '{"op":"rowHeight","sheet":"S","row":4,"height":null}'];
        yield 'freezePanes' => [static fn(WriteSession $book) => $book->freezePanes('S'), '{"op":"freezePanes","sheet":"S"}'];
        yield 'freezePanes of 0 rows, which is sent' => [static fn(WriteSession $book) => $book->freezePanes('S', rows: 0), '{"op":"freezePanes","sheet":"S","rows":0}'];
        yield 'freezePanes with rows and columns' => [static fn(WriteSession $book) => $book->freezePanes('S', rows: 1, columns: 2), '{"op":"freezePanes","sheet":"S","rows":1,"columns":2}'];
        yield 'protectSheet' => [static fn(WriteSession $book) => $book->protectSheet('S'), '{"op":"protectSheet","sheet":"S"}'];
        yield 'protectSheet with every argument, the keys of allow in either spelling' => [
            static fn(WriteSession $book) => $book->protectSheet('S', password: 'p', salt: 'c2FsdA==', spinCount: 1000, allow: ['format_cells' => true, 'autoFilter' => false]),
            '{"op":"protectSheet","sheet":"S","password":"p","salt":"c2FsdA==","spinCount":1000,"allow":{"formatCells":true,"autoFilter":false}}',
        ];
        yield 'protectSheet with an empty password and an empty allow, which are sent' => [static fn(WriteSession $book) => $book->protectSheet('S', password: '', allow: []), '{"op":"protectSheet","sheet":"S","password":"","allow":{}}'];
        yield 'unprotectSheet' => [static fn(WriteSession $book) => $book->unprotectSheet('S'), '{"op":"unprotectSheet","sheet":"S"}'];
    }

    /** @param callable(WriteSession): void $write */
    #[DataProvider('ops')]
    public function testAMethodSendsItsOpWithTheArgumentsGiven(callable $write, string $line): void
    {
        self::assertSame(['{"op":"create"}', $line, '{"op":"save"}'], WriteCli::sent($write));
    }

    /** @return iterable<string, array{callable(WriteSession): void, string}> */
    public static function refused(): iterable
    {
        yield 'a string that is not UTF-8' => [static fn(WriteSession $book) => $book->addSheet("\xff"), 'the value at "/name" is a string that is not UTF-8'];
        yield 'an argument that may be left out' => [static fn(WriteSession $book) => $book->style('N', numberFormat: "\xff"), 'the value at "/numberFormat" is a string that is not UTF-8'];
        yield 'NAN' => [static fn(WriteSession $book) => $book->columnWidth('S', 'A', NAN), 'the value at "/width" is NAN, which JSON has no number for'];
        yield 'an infinity' => [static fn(WriteSession $book) => $book->rowHeight('S', 1, -INF), 'the value at "/height" is -INF, which JSON has no number for'];
        yield 'an object in an array' => [static fn(WriteSession $book) => $book->style('N', font: ['color' => new \stdClass()]), 'the value at "/font/color" is of the type stdClass, which this package does not write as JSON'];
        yield 'two keys that are the same in camelCase' => [static fn(WriteSession $book) => $book->protectSheet('S', allow: ['format_cells' => true, 'formatCells' => true]), 'the value at "/allow" has two keys that are both formatCells in camelCase'];
        yield 'arrays nested too deep' => [static fn(WriteSession $book) => $book->style('N', border: ['left' => self::nested(512)]), 'the value at "/border/left" nests arrays and objects more than 512 deep'];
    }

    /** @param callable(WriteSession): void $write */
    #[DataProvider('refused')]
    public function testAnArgumentThatJsonCannotWriteThrowsAndSendsNothing(callable $write, string $message): void
    {
        $lines = WriteCli::sent(static function (WriteSession $book) use ($write, $message): void {
            self::assertRefused($message, static fn() => $write($book));
            $book->addSheet('After');
        });

        self::assertSame(['{"op":"create"}', '{"op":"addSheet","name":"After"}', '{"op":"save"}'], $lines);
    }

    public function testAMethodUsedAfterBuildEndedThrowsBeforeItLooksAtItsArguments(): void
    {
        $kept = null;
        WriteCli::sent(static function (WriteSession $book) use (&$kept): void {
            $kept = $book;
        });
        self::assertInstanceOf(WriteSession::class, $kept);

        $thrown = null;
        try {
            $kept->addSheet("\xff");
        } catch (ClosedException $e) {
            $thrown = [$e->getMessage(), $e->getPrevious()];
        }
        self::assertSame(['the write session has ended: use it only inside build', null], $thrown);
    }

    /** @return array<mixed> arrays nested `$depth` deep */
    private static function nested(int $depth): array
    {
        $array = [];
        for ($i = 1; $i < $depth; $i++) {
            $array = ['a' => $array];
        }

        return $array;
    }
}
