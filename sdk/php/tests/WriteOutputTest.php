<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\TestCase;
use XlsxGraft\Diagnostic;
use XlsxGraft\WriteOutput;
use XlsxGraft\WriteOutputSheet;
use XlsxGraft\WriteOutputStop;
use XlsxGraft\WriteOutputStylesPart;

/** The names, the order and the values of the properties of a write session's value. */
final class WriteOutputTest extends TestCase
{
    public function testEachPropertyHoldsWhatItWasMadeWith(): void
    {
        $sheet = new WriteOutputSheet('Data', true, 2, 5, 'appendRows');
        $stylesPart = new WriteOutputStylesPart(3, 1);
        $carried = new Diagnostic('c', 'm');
        $stop = new WriteOutputStop(4, 7);

        self::assertSame(['name' => 'Data', 'added' => true, 'firstRow' => 2, 'lastRow' => 5, 'rowsOp' => 'appendRows'], get_object_vars($sheet));
        self::assertSame(['cellFormats' => 3, 'cellFormatsAdded' => 1], get_object_vars($stylesPart));
        self::assertSame(['call' => 4, 'item' => 7], get_object_vars($stop));
        self::assertSame(
            ['workbook' => 'PK', 'sheets' => [$sheet], 'stylesPart' => $stylesPart, 'carriedDiagnostics' => [$carried], 'stop' => $stop],
            get_object_vars(new WriteOutput('PK', [$sheet], $stylesPart, [$carried], $stop)),
        );
    }
}
