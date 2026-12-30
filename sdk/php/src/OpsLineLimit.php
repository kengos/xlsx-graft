<?php

declare(strict_types=1);

namespace XlsxGraft;

/**
 * The longest line this package makes when it decides itself where a line
 * ends, from the policy of the {@see Writer}.
 *
 * @internal
 */
final class OpsLineLimit
{
    private const MOST = 64 * 1024;

    /**
     * The smaller of the policy's `maxOpsLineBytes` and 64 KiB, in bytes
     * without the line break. It is 64 KiB when `maxOpsLineBytes` is not an
     * integer of 1 or more: the engine refuses such a policy and reads no op.
     *
     * @param string|null $policy the policy as JSON, as {@see VerifierPolicy::json()} writes it
     */
    public static function of(?string $policy): int
    {
        $read = $policy === null ? null : json_decode($policy, true);
        $limit = is_array($read) ? $read['maxOpsLineBytes'] ?? null : null;

        return is_int($limit) && $limit >= 1 ? min($limit, self::MOST) : self::MOST;
    }
}
