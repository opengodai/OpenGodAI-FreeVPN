# Client privacy policy

OpenGodAI FreeVPN 0.1.12 and later do not collect advertising identifiers, analytics, crash uploads, browsing history, DNS query history, connection-event logs or persistent traffic-session history. There are no advertisements or advertising SDKs. Xray logging is forced off, including imported logging options. Core stdout and stderr are discarded. The client sends no usage telemetry to OpenGodAI.

Current traffic counters and a bounded chart exist only in memory during the active connection and are cleared on disconnect. Errors are shown as codes without an event history. Upgrading removes the known legacy core log and traffic-history files. This is file deletion, not a forensic secure erase guarantee on SSDs or backups.

The client retains user-imported nodes, subscriptions, preferences, security keys and the minimal recovery state needed to restore network settings after a crash. Subscriptions, DNS, configured VPN servers, explicit connectivity checks, release checks and GitHub links necessarily contact their corresponding services. Those providers and the operating system have independent policies; this client cannot guarantee their logging behavior. This policy is a source-code commitment, not an independent zero-logs audit.
