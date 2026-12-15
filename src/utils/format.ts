export function formatINR(value: number): string {
  const num = Number.isFinite(value) ? value : 0;
  return new Intl.NumberFormat("en-IN", {
    style: "currency",
    currency: "INR",
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  }).format(num);
}

export function formatINRCompact(value: number): string {
  return formatINR(value).replace(/\s+/g, "");
}

export function formatDateDDMMYYYY(value: string): string {
  const raw = value.trim();
  const yearFirst = raw.match(/^(\d{4})[-/.](\d{1,2})[-/.](\d{1,2})(?:$|[T\s])/);
  const dayFirst = raw.match(/^(\d{1,2})[-/.](\d{1,2})[-/.](\d{4})(?:$|[T\s])/);
  const parts = yearFirst
    ? [Number(yearFirst[3]), Number(yearFirst[2]), Number(yearFirst[1])]
    : dayFirst
    ? [Number(dayFirst[1]), Number(dayFirst[2]), Number(dayFirst[3])]
    : null;
  if (!parts) return raw;

  const [day, month, year] = parts;
  const parsed = new Date(Date.UTC(year, month - 1, day));
  if (
    parsed.getUTCFullYear() !== year ||
    parsed.getUTCMonth() !== month - 1 ||
    parsed.getUTCDate() !== day
  ) {
    return raw;
  }
  return `${String(day).padStart(2, "0")}/${String(month).padStart(2, "0")}/${year}`;
}

export function todayDDMMYYYY(): string {
  const d = new Date();
  const dd = String(d.getDate()).padStart(2, "0");
  const mm = String(d.getMonth() + 1).padStart(2, "0");
  const yyyy = d.getFullYear();
  return `${dd}/${mm}/${yyyy}`;
}

export function currentIndianFY(): string {
  const d = new Date();
  const y = d.getFullYear();
  return d.getMonth() >= 3 ? `${y}-${y + 1}` : `${y - 1}-${y}`;
}

export function sanitizeHoaClient(raw: string): string {
  const cleaned = raw.replace(/\s+/g, "").toUpperCase().replace(/[–—_]/g, "-");
  if (!cleaned) return "";
  if (cleaned.includes("-")) {
    const parts = cleaned.split("-").filter(Boolean);
    if (
      parts.length >= 7 &&
      parts.length <= 9 &&
      /^\d{2}$/.test(parts[0]) &&
      /^\d{4}$/.test(parts[1]) &&
      /^\d+$/.test(parts[2]) &&
      /^\d+$/.test(parts[3])
    ) {
      const tail = parts.slice(4);
      const vcIdx = tail.findIndex((t) => t === "V" || t === "C" || t === "N");
      if (vcIdx >= 0) {
        const vc = tail[vcIdx];
        const nums = tail.filter((_, i) => i !== vcIdx);
        if (nums.every((s) => /^\d+$/.test(s))) {
          const subMajor =
            parts[2].length === 3 && parts[2].startsWith("0")
              ? parts[2].slice(1)
              : parts[2];
          let resolved: [string, string, string, string] | null = null;
          if (nums.length === 4) {
            resolved =
              nums[0].length === 2 && nums[1].length === 3
                ? [nums[1], nums[0], nums[2], nums[3]]
                : [nums[0], nums[1], nums[2], nums[3]];
          } else if (nums.length === 3) {
            if (nums[0].length === 2 && nums[1].length === 3) {
              resolved = [nums[1], nums[0], nums[2], "00"];
            } else if (nums[1] === "00") {
              resolved = [nums[0], "00", nums[2], "00"];
            } else {
              resolved = [nums[0], "00", nums[1], nums[2]];
            }
          } else if (nums.length === 2) {
            resolved = [nums[0], "00", nums[1], "00"];
          }
          if (resolved) {
            return `${parts[0]}-${parts[1]}-${subMajor}-${parts[3]}-${resolved[0]}-${resolved[1]}-${resolved[2]}-${resolved[3]}-${vc}`;
          }
        }
      }
    }
    return parts.join("-");
  }
  if (cleaned.length === 19 && /^\d{18}[A-Z]$/.test(cleaned)) {
    return `${cleaned.slice(0, 4)}-${cleaned.slice(4, 6)}-${cleaned.slice(6, 9)}-${cleaned.slice(9, 11)}-${cleaned.slice(11, 14)}-${cleaned.slice(14, 16)}-${cleaned.slice(16, 18)}-${cleaned.slice(18)}`;
  }
  if (cleaned.length === 17 && /^\d{16}[A-Z]$/.test(cleaned)) {
    return `${cleaned.slice(0, 4)}-${cleaned.slice(4, 6)}-${cleaned.slice(6, 9)}-${cleaned.slice(9, 12)}-${cleaned.slice(12, 14)}-${cleaned.slice(14, 16)}-${cleaned.slice(16)}`;
  }
  return cleaned;
}

const ONES = [
  "", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine",
  "Ten", "Eleven", "Twelve", "Thirteen", "Fourteen", "Fifteen", "Sixteen",
  "Seventeen", "Eighteen", "Nineteen",
];
const TENS = [
  "", "", "Twenty", "Thirty", "Forty", "Fifty", "Sixty", "Seventy", "Eighty", "Ninety",
];

function belowThousand(n: number): string {
  const out: string[] = [];
  const h = Math.floor(n / 100);
  const rem = n % 100;
  if (h > 0) out.push(`${ONES[h]} Hundred`);
  if (rem > 0) {
    if (rem < 20) out.push(ONES[rem]);
    else {
      const t = TENS[Math.floor(rem / 10)];
      const o = ONES[rem % 10];
      out.push(o ? `${t}-${o}` : t);
    }
  }
  return out.join(" ");
}

function intToIndianWords(n: number): string {
  if (n === 0) return "Zero";
  const parts: string[] = [];
  const crore = Math.floor(n / 10000000);
  if (crore > 0) {
    parts.push(`${intToIndianWords(crore)} Crore`);
    n %= 10000000;
  }
  const lakh = Math.floor(n / 100000);
  if (lakh > 0) {
    parts.push(`${belowThousand(lakh)} Lakh`);
    n %= 100000;
  }
  const thousand = Math.floor(n / 1000);
  if (thousand > 0) {
    parts.push(`${belowThousand(thousand)} Thousand`);
    n %= 1000;
  }
  if (n > 0) parts.push(belowThousand(n));
  return parts.join(" ");
}

export function rupeesToWordsClient(amount: number): string {
  if (!Number.isFinite(amount)) return "Rupees Zero Only";
  const totalPaise = Math.round(Math.abs(amount) * 100);
  const rupees = Math.floor(totalPaise / 100);
  const paise = totalPaise % 100;
  const parts = [amount < 0 ? "Minus Rupees" : "Rupees", intToIndianWords(rupees)];
  if (paise > 0) {
    parts.push("and", intToIndianWords(paise), "Paise");
  }
  parts.push("Only");
  return parts.join(" ");
}
