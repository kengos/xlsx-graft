<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * Splits the rows of one call of a row method into the lines of one or more
 * ops. It takes the rows one at a time and returns each line once it is
 * complete, so it holds the rows of one line alone. It neither reads the rows
 * nor sends the lines.
 *
 * @internal
 */
final class RowsOpLines
{
    private const END = ']}';

    /** The line up to its first row, the same for each line of the call. */
    private readonly string $start;

    /** The line being made, without its end. */
    private string $line;

    /** How many rows are in the line being made. */
    private int $held = 0;

    /** How many rows were taken in all. */
    private int $count = 0;

    /**
     * @param string $head as {@see RowsOp::head()} returns it
     * @param int $limit the most bytes of a line of more than one row, its line break not counted
     */
    public function __construct(string $head, private readonly int $limit)
    {
        $this->start = $head.',"rows":[';
        $this->line = $this->start;
    }

    /**
     * Takes `$row`. When it would make the line being made longer than the
     * limit, returns that line and starts the next one with `$row`, otherwise
     * returns null. A row that alone makes a line longer than the limit gets a
     * line of its own.
     *
     * @throws \InvalidArgumentException as {@see RowJson::text()} does
     */
    public function add(mixed $row): ?RowsLine
    {
        $text = RowJson::text($row, $this->count);
        $complete = null;
        if ($this->held > 0 && strlen($this->line) + strlen(',') + strlen($text) + strlen(self::END) > $this->limit) {
            $complete = $this->end();
            $this->line = $this->start;
            $this->held = 0;
        }
        $this->line .= $this->held === 0 ? $text : ",{$text}";
        $this->held++;
        $this->count++;

        return $complete;
    }

    /** The line of the rows not returned yet, which has no row when none was taken. */
    public function end(): RowsLine
    {
        return new RowsLine($this->line.self::END, $this->count - $this->held);
    }
}
