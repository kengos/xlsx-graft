<?php

declare(strict_types=1);

namespace XlsxGraft\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\RequiresPhpExtension;
use PHPUnit\Framework\Attributes\TestWith;
use PHPUnit\Framework\TestCase;
use XlsxGraft\Tests\Support\ChildPhp;
use XlsxGraft\UserHandlers;

/**
 * UserHandlers: code run while the error handler and the signal handlers that
 * the caller set are kept from running. The signal is SIGUSR1, which each test
 * sends to its own process.
 */
#[RequiresPhpExtension('pcntl')]
#[RequiresPhpExtension('posix')]
final class UserHandlersTest extends TestCase
{
    /** @var list<string> the messages the caller's error handler got */
    private array $messages = [];

    /** How many times the signal handler of {@see self::countSignals()} ran. */
    private int $signals = 0;

    private bool $asyncSignals;

    protected function setUp(): void
    {
        set_error_handler(function (int $level, string $message): bool {
            $this->messages[] = $message;

            return true;
        });
        $this->asyncSignals = pcntl_async_signals(true);
    }

    protected function tearDown(): void
    {
        restore_error_handler();
        pcntl_signal(SIGUSR1, SIG_DFL);
        pcntl_async_signals($this->asyncSignals);
    }

    public function testAWarningOfTheBodyDoesNotReachTheCallersHandlerAndItsReasonIsKept(): void
    {
        $why = UserHandlers::aside(static function (): ?string {
            error_clear_last();
            @unlink('/nonexistent/file');

            return error_get_last()['message'] ?? null;
        });

        self::assertSame('unlink(/nonexistent/file): No such file or directory', $why);
        self::assertSame([], $this->messages);
        trigger_error('after', E_USER_WARNING);
        self::assertSame(['after'], $this->messages);
    }

    public function testTheCallersHandlerIsSetAgainWhenTheBodyThrows(): void
    {
        $thrown = new \RuntimeException('of the body');
        $caught = null;
        try {
            UserHandlers::aside(static fn() => throw $thrown);
        } catch (\RuntimeException $e) {
            $caught = $e;
        }
        self::assertSame($thrown, $caught);
        trigger_error('after', E_USER_WARNING);

        self::assertSame(['after'], $this->messages);
    }

    public function testASignalHandlerRunsWhenTheBodyHasEndedAndNotInIt(): void
    {
        $this->countSignals();
        $inBody = UserHandlers::aside(function (): int {
            self::sendSignal();

            return $this->signals;
        });

        self::assertSame([0, 1], [$inBody, $this->signals]);
        self::assertTrue(pcntl_async_signals());
    }

    public function testAnExceptionOfASignalHandlerIsThrownOnceTheBodyHasEnded(): void
    {
        $thrown = new \DomainException('of the signal handler');
        pcntl_signal(SIGUSR1, static fn() => throw $thrown);
        $steps = [];
        $caught = null;
        try {
            UserHandlers::aside(static function () use (&$steps): void {
                $steps[] = 'started';
                self::sendSignal();
                $steps[] = 'ended';
            });
        } catch (\DomainException $e) {
            $caught = $e;
        }

        self::assertSame($thrown, $caught);
        self::assertSame(['started', 'ended'], $steps);
        self::assertTrue(pcntl_async_signals());
        trigger_error('after', E_USER_WARNING);
        self::assertSame(['after'], $this->messages);
    }

    public function testAWarningOfASignalHandlerReachesTheCallersErrorHandler(): void
    {
        pcntl_signal(SIGUSR1, static fn() => trigger_error('of the signal handler', E_USER_WARNING));
        UserHandlers::aside(self::sendSignal(...));

        self::assertSame(['of the signal handler'], $this->messages);
    }

    public function testAnExceptionOfTheBodyIsThePreviousOfTheOneASignalHandlerThrows(): void
    {
        $ofHandler = new \DomainException('of the signal handler');
        $ofBody = new \RuntimeException('of the body');
        pcntl_signal(SIGUSR1, static fn() => throw $ofHandler);
        $caught = null;
        try {
            UserHandlers::aside(static function () use ($ofBody): void {
                self::sendSignal();

                throw $ofBody;
            });
        } catch (\Exception $e) {
            $caught = $e;
        }

        self::assertSame($ofHandler, $caught);
        self::assertSame($ofBody, $caught->getPrevious());
    }

    public function testASignalIsLeftToAnApplicationThatDispatchesItself(): void
    {
        $this->countSignals();
        pcntl_async_signals(false);
        UserHandlers::aside(self::sendSignal(...));

        self::assertSame(0, $this->signals);
        self::assertFalse(pcntl_async_signals());
        pcntl_signal_dispatch();
        self::assertSame(1, $this->signals);
    }

    public function testAnAsideInsideAnotherLeavesTheSignalToTheOuterOne(): void
    {
        $this->countSignals();
        $afterInner = UserHandlers::aside(function (): int {
            UserHandlers::aside(self::sendSignal(...));

            return $this->signals;
        });

        self::assertSame([0, 1], [$afterInner, $this->signals]);
    }

    public function testDispatchRunsASignalHandlerInTheBodyWithTheCallersErrorHandler(): void
    {
        pcntl_signal(SIGUSR1, function (): void {
            $this->signals++;
            trigger_error('of the signal handler', E_USER_WARNING);
        });
        [$before, $after, $why] = UserHandlers::aside(function (): array {
            self::sendSignal();
            $before = $this->signals;
            UserHandlers::dispatch();
            $after = $this->signals;
            error_clear_last();
            @unlink('/nonexistent/file');

            return [$before, $after, error_get_last()['message'] ?? null];
        });

        self::assertSame([0, 1, 'unlink(/nonexistent/file): No such file or directory'], [$before, $after, $why]);
        self::assertSame(['of the signal handler'], $this->messages);
        self::assertTrue(pcntl_async_signals());
    }

    public function testAnExceptionOfASignalHandlerLeavesDispatchAndNoHandlerRunsInTheFinally(): void
    {
        $thrown = new \DomainException('of the first signal');
        pcntl_signal(SIGUSR1, function () use ($thrown): void {
            $this->signals++;
            $this->signals === 1 && throw $thrown;
        });
        $steps = [];
        $caught = null;
        try {
            UserHandlers::aside(function () use (&$steps): void {
                try {
                    self::sendSignal();
                    UserHandlers::dispatch();
                    $steps[] = 'dispatch returned';
                } finally {
                    self::sendSignal();
                    $steps[] = $this->signals;
                }
            });
        } catch (\DomainException $e) {
            $caught = $e;
        }

        self::assertSame($thrown, $caught);
        self::assertSame([[1], 2], [$steps, $this->signals]);
        self::assertTrue(pcntl_async_signals());
        trigger_error('after', E_USER_WARNING);
        self::assertSame(['after'], $this->messages);
    }

    public function testDispatchDoesNothingOutsideAsideAndForAnApplicationThatDispatchesItself(): void
    {
        $this->countSignals();
        pcntl_async_signals(false);
        self::sendSignal();
        UserHandlers::dispatch();
        UserHandlers::aside(UserHandlers::dispatch(...));

        self::assertSame(0, $this->signals);
        pcntl_signal_dispatch();
        self::assertSame(1, $this->signals);
    }

    public function testAnAsideInsideAnotherSetsTheErrorHandlerAsideOnce(): void
    {
        pcntl_signal(SIGUSR1, static fn() => trigger_error('of the signal handler', E_USER_WARNING));
        $inBody = UserHandlers::aside(fn(): array => UserHandlers::aside(function (): array {
            self::sendSignal();
            UserHandlers::dispatch();

            return $this->messages;
        }));

        self::assertSame(['of the signal handler'], $inBody);
    }

    public function testASignalHandlerThatUsesAsideInDispatchLeavesTheSignalsHeld(): void
    {
        pcntl_signal(SIGUSR1, function (): void {
            $this->signals++;
            UserHandlers::aside(UserHandlers::dispatch(...));
        });

        self::assertSame([1, 1, 2], $this->signalsAroundASecondOneInTheBody());
    }

    public function testAnAsideOfASignalHandlerInDispatchSetsTheErrorHandlerAside(): void
    {
        pcntl_signal(SIGUSR1, function (): void {
            $this->signals++;
            UserHandlers::aside(static fn() => @unlink('/nonexistent/file'));
        });
        UserHandlers::aside(static function (): void {
            self::sendSignal();
            UserHandlers::dispatch();
        });

        self::assertSame([1, []], [$this->signals, $this->messages]);
    }

    public function testASignalHandlerThatTurnsAsyncSignalsOnInDispatchLeavesTheSignalsHeld(): void
    {
        pcntl_signal(SIGUSR1, function (): void {
            $this->signals++;
            pcntl_async_signals(true);
        });

        self::assertSame([1, 1, 2], $this->signalsAroundASecondOneInTheBody());
    }

    public function testAsyncSignalsThatASignalHandlerTurnsOnAsAsideTurnsThemOffAreTurnedOffAgain(): void
    {
        // No test can time a signal for the moment when the call returns. So a function that the package calls in place
        // of PHP's own one leaves the setting as such a signal handler does, once.
        [$status, $stdout, $stderr] = ChildPhp::run(sys_get_temp_dir(), <<<'PHP'
            eval('namespace XlsxGraft; function pcntl_async_signals(?bool $on = null): bool {
                static $handlers = 1;
                $before = \pcntl_async_signals($on);
                $on === false && $handlers-- > 0 && \pcntl_async_signals(true);

                return $before;
            }');
            pcntl_async_signals(true);
            echo json_encode([XlsxGraft\UserHandlers::aside(pcntl_async_signals(...)), pcntl_async_signals()]);
            PHP);

        self::assertSame([0, '[false,true]', ''], [$status, $stdout, $stderr]);
    }

    public function testAnExceptionOfASecondSignalHandlerAsDispatchEndsKeepsTheCallersErrorHandler(): void
    {
        // As above, a function in place of PHP's own one: it throws as a handler that runs before the call does, which
        // PHP runs only with async signals on. The first call is that of aside(), the second one that of dispatch().
        [$status, $stdout, $stderr] = ChildPhp::run(sys_get_temp_dir(), <<<'PHP'
            eval('namespace XlsxGraft; function set_error_handler(callable $handler): ?callable {
                static $calls = 0;
                ++$calls === 2 && \pcntl_async_signals() && throw new \DomainException("of the second signal handler");

                return \set_error_handler($handler);
            }');
            set_error_handler(function (int $level, string $message): bool {
                echo $message, ' ';

                return true;
            });
            pcntl_async_signals(true);
            pcntl_signal(SIGUSR1, fn() => pcntl_async_signals(true));
            try {
                XlsxGraft\UserHandlers::aside(function (): void {
                    posix_kill(getmypid(), SIGUSR1);
                    XlsxGraft\UserHandlers::dispatch();
                    trigger_error('of the body', E_USER_WARNING);
                });
            } catch (DomainException) {
            }
            trigger_error('after', E_USER_WARNING);
            PHP);

        self::assertSame([0, 'after '], [$status, $stdout]);
        self::assertStringContainsString('of the body', $stderr);
    }

    /** @param string $atReturn what a signal handler that runs as the call of dispatch() returns does */
    #[TestWith(['\pcntl_async_signals(true);', '[false]of the application '])]
    #[TestWith(['throw new \DomainException("of the second signal handler");', 'of the application '])]
    public function testASecondSignalHandlerAsDispatchTurnsAsyncSignalsOffLeavesTheHandlersAsTheyWere(string $atReturn, string $expected): void
    {
        // As above, a function in place of PHP's own one. Async signals are on before a call that turns them off twice:
        // in aside(), and in dispatch() after the handler of SIGUSR1 turned them on.
        [$status, $stdout, $stderr] = ChildPhp::run(sys_get_temp_dir(), <<<PHP
            eval('namespace XlsxGraft; function pcntl_async_signals(?bool \$on = null): bool {
                static \$calls = 0;
                \$before = \pcntl_async_signals(\$on);
                if (\$on === false && \$before && ++\$calls === 2) { {$atReturn} }

                return \$before;
            }');
            set_error_handler(function (int \$level, string \$message): bool {
                echo \$message, ' ';

                return true;
            });
            pcntl_async_signals(true);
            pcntl_signal(SIGUSR1, fn() => pcntl_async_signals(true));
            try {
                XlsxGraft\UserHandlers::aside(function (): void {
                    posix_kill(getmypid(), SIGUSR1);
                    XlsxGraft\UserHandlers::dispatch();
                    echo json_encode([pcntl_async_signals()]);
                });
            } catch (DomainException) {
            }
            trigger_error('of the application', E_USER_WARNING);
            PHP);

        self::assertSame([0, $expected, ''], [$status, $stdout, $stderr]);
    }

    /** @return iterable<string, array{string, string}> the function disabled, and what pcntl_async_signals() returns after */
    public static function functionsThatHoldSignals(): iterable
    {
        yield 'pcntl_async_signals' => ['pcntl_async_signals', '"none"'];
        yield 'pcntl_signal_dispatch' => ['pcntl_signal_dispatch', 'true'];
    }

    #[DataProvider('functionsThatHoldSignals')]
    public function testTheBodyRunsWhereSignalsCannotBeDispatched(string $disabled, string $async): void
    {
        [$status, $stdout, $stderr] = ChildPhp::run(sys_get_temp_dir(), <<<'PHP'
            $async = fn(?bool $on = null) => function_exists('pcntl_async_signals') ? pcntl_async_signals($on) : 'none';
            $async(true);
            echo XlsxGraft\UserHandlers::aside(fn() => 'of the body'), ' ', json_encode($async());
            PHP, [], $disabled);

        self::assertSame([0, "of the body {$async}", ''], [$status, $stdout, $stderr]);
    }

    private function countSignals(): void
    {
        pcntl_signal(SIGUSR1, function (): void {
            $this->signals++;
        });
    }

    /**
     * Calls aside() with a body that dispatches a signal, and then sends a
     * second one and dispatches it.
     *
     * @return array{int, int, int} how many times the signal handler had run after the first dispatch(), after the
     *                              second signal and after the second dispatch()
     */
    private function signalsAroundASecondOneInTheBody(): array
    {
        return UserHandlers::aside(function (): array {
            self::sendSignal();
            UserHandlers::dispatch();
            $counts = [$this->signals];
            self::sendSignal();
            $counts[] = $this->signals;
            UserHandlers::dispatch();
            $counts[] = $this->signals;

            return $counts;
        });
    }

    /** Sends SIGUSR1 to this process, which has it when the method returns. */
    private static function sendSignal(): void
    {
        posix_kill((int) getmypid(), SIGUSR1);
    }
}
