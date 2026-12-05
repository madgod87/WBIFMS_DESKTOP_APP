#let data = json("sanction_data.json")

#set page(
  paper: "a4",
  margin: (top: 18mm, bottom: 18mm, left: 20mm, right: 18mm),
  footer: context [
    #set text(size: 8.5pt, fill: luma(100))
    #line(length: 100%, stroke: 0.4pt + luma(180))
    #v(2pt)
    EMD Refund Bill No: #data.bill_no #h(1fr) Page #counter(page).display("1 of 1", both: true)
  ]
)

#set text(font: ("Times New Roman", "Liberation Serif", "Georgia"), size: 10.5pt)
#set par(justify: true, leading: 0.7em)

#align(center)[
  #text(size: 11pt, weight: "bold")[GOVERNMENT OF WEST BENGAL] \
  #text(size: 13pt, weight: "bold")[#data.office_name] \
  #text(size: 10pt)[#data.office_address] \
  #v(4pt)
  #line(length: 100%, stroke: 1.2pt)
]

#v(6pt)

#grid(
  columns: (1fr, 1fr),
  align: (left, right),
  [*Sanction Order No:* #data.sanction_order_no],
  [*Date:* #data.sanction_date],
)

#v(10pt)

#align(center)[
  #text(size: 12pt, weight: "bold", tracking: 0.4pt)[#underline[ORDER FOR REFUND OF EARNEST MONEY DEPOSIT (EMD)]]
]

#v(8pt)

Sanction is hereby accorded by the undersigned for refund of Earnest Money Deposit (EMD) amounting to *#data.total_amount_inr* (*#data.total_amount_words*) in favour of the contractor(s) / agency(ies) listed below against the original GRN / Challan deposit(s) duly verified with Treasury records#if data.purpose_text != "" [ towards *#data.purpose_text*].

#v(6pt)

#box(
  width: 100%,
  inset: 8pt,
  stroke: 0.6pt + luma(150),
  radius: 2pt,
)[
  #grid(
    columns: (auto, 1fr),
    row-gutter: 5pt,
    column-gutter: 10pt,
    [*Head of Account:*], [#data.hoa_accounting #if data.hoa_description != "" [ — #data.hoa_description]],
    [*Bill No & Date:*], [#data.bill_no dated #data.bill_date],
    [*Financial Year / Treasury:*], [#data.financial_year | #data.treasury_name],
  )
]

#v(10pt)

*1. Details of EMD Refund Beneficiaries & Original Deposit Verification:*
#v(4pt)
#table(
  columns: (28pt, 1.3fr, 0.9fr, 0.8fr, 72pt, 95pt),
  align: (center, left, left, left, center, right),
  stroke: 0.6pt + luma(120),
  inset: 5pt,
  fill: (_, row) => if row == 0 { luma(238) } else { none },
  [*Sl.*], [*Payee / Agency Name*], [*GRN Number*], [*Challan No.*], [*Challan Date*], [*Refund Amt (₹)*],
  ..data.beneficiaries.map(b => (
    [#b.sl_no],
    [#b.beneficiary_name],
    [#b.grn_number],
    [#b.challan_no],
    [#b.challan_date],
    [#b.amount_inr],
  )).flatten(),
  table.cell(colspan: 5, align: right)[*TOTAL REFUND AMOUNT*],
  [*#data.total_amount_inr*],
)

#v(4pt)
*In Words:* #data.total_amount_words.

#v(8pt)
*2. Reference Allotment / Deposit Head Verification:*
#v(4pt)
#table(
  columns: (1fr, 1.2fr, 85pt, 105pt),
  align: (left, left, center, right),
  stroke: 0.6pt + luma(120),
  inset: 5pt,
  fill: (_, row) => if row == 0 { luma(242) } else { none },
  [*WBIFMS Allotment / Ref ID*], [*Memo / Ref No.*], [*Date*], [*Amount Charged*],
  ..data.allotments.map(a => (
    [#a.wbifms_allotment_id],
    [#a.memo_no],
    [#a.allotment_date],
    [#a.amount_charged_inr],
  )).flatten(),
)

#v(8pt)
Certified that the Earnest Money Deposit(s) mentioned above were actually deposited into Government Account via the quoted GRN / Challan particulars, have not been refunded previously, and no Government dues are pending against the payee(s).

#v(24pt)

#block(breakable: false)[
  #align(right)[
    #box(width: 220pt)[
      #align(center)[
        #v(22pt)
        *#data.ddo_designation* \
        #data.office_name \
        #data.office_address
      ]
    ]
  ]

  #v(14pt)
  #grid(
    columns: (1fr, 1fr),
    align: (left, right),
    [*Memo No:* #data.sanction_order_no / 1(3)],
    [*Date:* #data.sanction_date],
  )
  #v(4pt)
  *Copy forwarded for information and necessary action to:*
  #enum(
    [The Treasury Officer, #data.treasury_name.],
    [The Accounts Section / Cashier of this office.],
    [Office Copy / Guard File.],
  )
]
