# frozen_string_literal: true

module XlsxGraft
  # One thing the engine reported. `code` is the stable, machine-readable
  # part; `message` is for people.
  #
  # The engine's own diagnostics ({Result#diagnostics} of a read) carry every
  # field of the JSON every host prints, keys as written there: `severity`
  # ("error", "warn" or "notice"), `args`, `location`, `decided_by` (its
  # `decidedBy`) and `fix`. One the gem makes from a C ABI status
  # ({StatusDiagnostic}) is an "error" with `args` and `location` empty and
  # no `decided_by` or `fix`.
  #
  # `message` is one short line when it quotes a path, a name, an argument or
  # the operating system's words. `detail` is then the same message with that
  # text whole, line feeds and control characters included, and nil when
  # `message` is whole, or when what it cuts is the workbook's or the engine's:
  # `detail || message` is the fullest there is. It is the engine's
  # `error.detail`, or made by the gem for a diagnostic of its own, and always
  # valid UTF-8. A diagnostic of {Result#diagnostics} has none
  # (`args["detail"]` of some codes is another thing: the workbook's words).
  Diagnostic = Data.define(:code, :severity, :message, :args, :location, :decided_by, :fix,
                           :detail) do
    def initialize(code:, severity:, message:, args:, location:, decided_by:, fix:, detail: nil)
      super
    end
  end
end
