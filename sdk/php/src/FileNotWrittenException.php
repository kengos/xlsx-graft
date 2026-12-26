<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * A temporary folder that cannot be made, or a file that cannot be written in
 * one. Its message is the reason. {@see TemporaryFolder} throws it, and no
 * method that a user of the package calls lets it out.
 *
 * @internal
 */
final class FileNotWrittenException extends \RuntimeException {}
