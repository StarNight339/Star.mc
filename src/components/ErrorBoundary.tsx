import { Component, ErrorInfo, ReactNode } from "react";

/** กันหน้าจอขาวทั้งแอปเวลา component ใดพัง: แสดงข้อความ + ปุ่มลองอีกครั้งแทน */
export class ErrorBoundary extends Component<{ children: ReactNode; resetKey?: unknown }, { error?: Error }> {
  state: { error?: Error } = {};

  static getDerivedStateFromError(error: Error) {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error(error, info.componentStack);
  }

  componentDidUpdate(prev: { resetKey?: unknown }) {
    // เปลี่ยนหน้า → ล้าง error ให้หน้าใหม่แสดงได้ปกติ
    if (this.state.error && prev.resetKey !== this.props.resetKey) this.setState({ error: undefined });
  }

  render() {
    const { error } = this.state;
    if (!error) return this.props.children;
    return (
      <div className="grid h-full place-items-center p-8">
        <div className="glass max-w-lg rounded-2xl p-6">
          <h2 className="text-lg font-semibold">เกิดข้อผิดพลาดในหน้านี้</h2>
          <p className="mt-1 text-sm text-muted">ส่วนอื่นของ Launcher ยังคงใช้งานได้ตามปกติ กรุณาลองอีกครั้งหรือไปยังหน้าอื่น</p>
          <pre className="mt-4 max-h-40 overflow-auto rounded-xl bg-black/30 p-3 text-[11px] text-red-200 select-text">
            {error.message}
          </pre>
          <button
            onClick={() => this.setState({ error: undefined })}
            className="mt-4 rounded-xl bg-white/10 px-4 py-2 text-sm font-medium ring-1 ring-white/10 hover:bg-white/15"
          >
            ลองอีกครั้ง
          </button>
        </div>
      </div>
    );
  }
}
