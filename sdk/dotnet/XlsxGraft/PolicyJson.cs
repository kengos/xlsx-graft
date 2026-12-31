// Writes the host's policy as JSON text and has the engine check it
// (engine/capi/include/xlsx_graft.h, xlsx_graft_policy_check), for the types
// that take a policy in their constructor.

using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace XlsxGraft;

internal static class PolicyJson
{
    /// <summary>The policy's JSON text, when the engine takes it; <c>"null"</c> for no policy, which is not checked.</summary>
    /// <param name="call">The functions that check the policy.</param>
    /// <param name="policy">The host's policy, or <see langword="null"/> for the engine's defaults.</param>
    /// <exception cref="PolicyInvalidException">The engine does not take the policy.</exception>
    /// <exception cref="ArgumentException">The policy holds a value JSON cannot write, or nests too deep for JSON.</exception>
    internal static string Checked(VerifyCall call, JsonObject? policy)
    {
        if (policy is null)
        {
            return "null";
        }

        var json = Json(policy);
        var (status, report) = call.Policy(Encoding.UTF8.GetBytes(json));
        var result = VerifyReport.Call(status, report);
        return result.Success
            ? json
            : throw new PolicyInvalidException(result.Error is null ? result.Diagnostics : [result.Error, .. result.Diagnostics]);
    }

    /// <summary>
    /// The <c>maxOpsLineBytes</c> of the policy's JSON text that
    /// <see cref="Checked"/> returned, which is the text the engine takes;
    /// <see langword="null"/> for no policy and for a policy that sets none.
    /// </summary>
    /// <param name="json">What <see cref="Checked"/> returned.</param>
    internal static long? MaxOpsLineBytes(string json)
    {
        using var document = JsonDocument.Parse(json);
        var policy = document.RootElement;
        return policy.ValueKind == JsonValueKind.Object
            && policy.TryGetProperty("maxOpsLineBytes", out var value)
            && value.ValueKind == JsonValueKind.Number
            && value.TryGetInt64(out var bytes)
                ? bytes
                : null;
    }

    private static string Json(JsonObject policy)
    {
        try
        {
            return policy.ToJsonString();
        }
        catch (Exception error) when (error is ArgumentException or InvalidOperationException or NotSupportedException or JsonException)
        {
            throw new ArgumentException($"the policy cannot be written as JSON: {Quoted.Of(error.Message)}", nameof(policy), error);
        }
    }
}
