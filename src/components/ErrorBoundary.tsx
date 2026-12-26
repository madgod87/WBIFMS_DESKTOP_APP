import React from "react";
import { AlertTriangle, Copy, RefreshCw } from "lucide-react";

interface ErrorBoundaryProps {
  children: React.ReactNode;
  scope?: string;
}

interface ErrorBoundaryState {
  hasError: boolean;
  errorMessage: string;
  stack: string;
}

export class ErrorBoundary extends React.Component<ErrorBoundaryProps, ErrorBoundaryState> {
  constructor(props: ErrorBoundaryProps) {
    super(props);
    this.state = { hasError: false, errorMessage: "", stack: "" };
  }

  static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return {
      hasError: true,
      errorMessage: error?.message || String(error),
      stack: error?.stack || "",
    };
  }

  componentDidCatch(error: Error, info: React.ErrorInfo): void {
    console.error("WBIFMS UI ErrorBoundary caught error:", error, info);
  }

  render() {
    if (!this.state.hasError) {
      return this.props.children;
    }

    const details = `${this.props.scope ? `[${this.props.scope}] ` : ""}${this.state.errorMessage}\n${this.state.stack}`;

    return (
      <div className="m-6 rounded-xl border border-rose-200 bg-rose-50/80 p-6 text-rose-950 shadow-sm">
        <div className="flex items-start gap-3">
          <AlertTriangle className="w-6 h-6 text-rose-600 shrink-0 mt-0.5" />
          <div className="flex-1 space-y-2">
            <h3 className="text-base font-bold">
              Something went wrong{this.props.scope ? ` in ${this.props.scope}` : ""}
            </h3>
            <p className="text-xs text-rose-800">
              Your database is safe. Try reloading this section or copy the error details for troubleshooting.
            </p>
            <pre className="max-h-40 overflow-auto rounded-lg bg-white border border-rose-200 p-3 text-[11px] font-mono text-rose-900">
              {this.state.errorMessage}
            </pre>
            <div className="flex flex-wrap gap-2 pt-1">
              <button
                type="button"
                onClick={() => this.setState({ hasError: false, errorMessage: "", stack: "" })}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-rose-700 text-white rounded-lg hover:bg-rose-800"
              >
                <RefreshCw className="w-3.5 h-3.5" />
                Retry Section
              </button>
              <button
                type="button"
                onClick={() => {
                  navigator.clipboard?.writeText(details).catch(() => {});
                }}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold bg-white border border-rose-300 text-rose-800 rounded-lg hover:bg-rose-100"
              >
                <Copy className="w-3.5 h-3.5" />
                Copy Error Details
              </button>
            </div>
          </div>
        </div>
      </div>
    );
  }
}
