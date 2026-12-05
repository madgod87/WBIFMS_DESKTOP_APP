#let data = json("sanction_data.json")

#set page(
  paper: "a4",
  margin: (top: 18mm, bottom: 18mm, left: 20mm, right: 18mm),
  footer: context [
    #set text(size: 8.5pt, fill: luma(100))
    #line(length: 100%, stroke: 0.4pt + luma(180))
    #v(2pt)
    WBIFMS Bill No: #data.bill_no #h(1fr) Page #counter(page).display("1 of 1", both: true)
  ]
)

#set text(font: ("Times New Roman", "Liberation Serif", "Georgia"), size: 10.5pt)
#set par(justify: true, leading: 0.7em)

// Office Header
#align(center)[
  #text(size: 11pt, weight: "bold")[GOVERNMENT OF WEST BENGAL] \
  #text(size: 13pt, weight: "bold")[#data.office_name] \
  #text(size: 10pt)[#data.office_address] \
  #v(4pt)
  #line(length: 100%, stroke: 1.2pt)
]

#v(6pt)

// Memo & Date row
#grid(
  columns: (1fr, 1fr),
  align: (left, right),
  [*Sanction Order No:* #data.sanction_order_no],
  [*Date:* #data.sanction_date],
)

#v(10pt)

#align(center)[
  #text(size: 12pt, weight: "bold", tracking: 0.5pt)[#underline[SANCTION ORDER]]
]

#v(8pt)

// "Magic Paragraph" — Standard Sanction Order
Sanction is hereby accorded by the undersigned for drawal and disbursement of an amount of *#data.total_amount_inr* (*#data.total_amount_words*) towards *#if data.purpose_text != "" { data.purpose_text } else { "official expenditure as per approved vouchers and office records" }* in favour of the payee(s) / beneficiary(ies) detailed below during the Financial Year *#data.financial_year*.

#v(6pt)

// Head of Account & Allotment Details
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
    [*DDO Code / Treasury:*], [#data.ddo_code / #data.treasury_name],
  )
]

#v(10pt)

*1. Details of Payee / Beneficiary:*
#v(4pt)
#table(
  columns: (32pt, 1fr, 105pt),
  align: (center, left, right),
  stroke: 0.6pt + luma(120),
  inset: 6pt,
  fill: (_, row) => if row == 0 { luma(238) } else { none },
  [*Sl.*], [*Name of Beneficiary / Payee*], [*Amount (₹)*],
  ..data.beneficiaries.map(b => (
    [#b.sl_no],
    [#b.beneficiary_name],
    [#b.amount_inr],
  )).flatten(),
  table.cell(colspan: 2, align: right)[*TOTAL SANCTIONED AMOUNT*],
  [*#data.total_amount_inr*],
)

#v(4pt)
*In Words:* #data.total_amount_words.

#v(10pt)

*2. Allotment / Sanction ID Charged:*
#v(4pt)
#table(
  columns: (1fr, 1.2fr, 85pt, 105pt),
  align: (left, left, center, right),
  stroke: 0.6pt + luma(120),
  inset: 5pt,
  fill: (_, row) => if row == 0 { luma(242) } else { none },
  [*WBIFMS Allotment ID*], [*Memo / G.O. No.*], [*Allotment Date*], [*Amount Charged*],
  ..data.allotments.map(a => (
    [#a.wbifms_allotment_id],
    [#a.memo_no],
    [#a.allotment_date],
    [#a.amount_charged_inr],
  )).flatten(),
)

#v(8pt)
The charge is debitable to the Head of Account *#data.hoa_accounting* during the Financial Year *#data.financial_year* and is covered by valid allotment under WBIFMS.

#v(24pt)

// Non-splitting DDO/BDO Signature Block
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
