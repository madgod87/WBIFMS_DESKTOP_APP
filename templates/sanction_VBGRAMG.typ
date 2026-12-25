#let data = json("sanction_data.json")

#set page(
  paper: "a4",
  margin: (top: 15mm, bottom: 18mm, left: 16mm, right: 16mm),
  footer: context [
    #set text(size: 8.5pt, fill: black)
    #align(right)[Page #counter(page).display() of #counter(page).final().first()]
  ],
)

#set text(font: ("Georgia", "Times New Roman", "Liberation Serif", "Libertinus Serif"), size: 10.5pt, fill: black, stroke: 0.18pt + black)
#set par(justify: true, leading: 0.55em)
#show table: set par(justify: false)

// Top-left Bill Number + Centered Emblem & Office Header
#box(width: 100%)[
  #place(top + left)[
    #box(width: 140pt)[
      #set text(size: 8.5pt)
      #set par(leading: 0.45em, justify: false)
      Bill Number: #data.bill_no
    ]
  ]
  #align(center)[
    #set par(leading: 0.48em, justify: false)
    #if data.emblem_file != "" [
      #image(data.emblem_file, width: 32pt)
      #v(3pt)
    ]
    *Government of West Bengal* \
    #data.office_name \
    #data.office_address \
    #if data.office_email != "" [Email-id: #data.office_email]
  ]
]

#v(2pt)
#line(length: 100%, stroke: 0.85pt + black)
#v(2pt)

// Memo & Date
#grid(
  columns: (1fr, 1fr),
  align: (left, right),
  [Memo No.: #data.sanction_order_no],
  [Date: #data.sanction_date],
)

#v(6pt)

// Recipient
#block[
  #set par(leading: 0.48em, justify: false)
  To, \
  The Treasury Officer \
  #data.treasury_name \
  #if data.treasury_address != "" [#data.treasury_address]
]

#v(4pt)

#align(center)[
  #text(size: 10.5pt, weight: "bold")[#underline[Subject: SANCTION ORDER OF VB-G RAM-G.]]
]

#v(6pt)

#par(justify: true, first-line-indent: 2em, leading: 0.55em)[
  Sanction of #data.total_amount_plain (#data.total_amount_words) is given for the purpose as mentioned below from the Head of Account #data.hoa_accounting.
]

#if data.purpose_text != "" [
  #v(4pt)
  #par(justify: false)[Purpose: #data.purpose_text]
]

#v(4pt)

#table(
  columns: (50pt, 1fr, 105pt),
  align: (right, left, right),
  stroke: 0.65pt + black,
  fill: none,
  inset: (x: 5pt, y: 4.5pt),
  table.header(
    repeat: true,
    [*SL. NO*], [*DESCRIPTION*], [*AMOUNT*],
  ),
  ..data.beneficiaries.map(b => (
    [#b.sl_no],
    [#b.beneficiary_name],
    [#b.amount_inr],
  )).flatten(),
  [], [*TOTAL*], [*#data.total_amount_inr*],
)

#if data.ftos.len() > 0 [
  #v(6pt)
  #if data.show_fto_deductions [
    #set text(size: 8.5pt)
    #let fto_cols = (
      28pt,
      1fr,
      64pt,
      ..if data.show_fto_it { (48pt,) } else { () },
      ..if data.show_fto_cess { (48pt,) } else { () },
      ..if data.show_fto_cgst { (48pt,) } else { () },
      ..if data.show_fto_sgst { (48pt,) } else { () },
      ..if data.show_fto_sd { (48pt,) } else { () },
      64pt,
    )
    #let fto_align = (
      right,
      left,
      right,
      ..if data.show_fto_it { (right,) } else { () },
      ..if data.show_fto_cess { (right,) } else { () },
      ..if data.show_fto_cgst { (right,) } else { () },
      ..if data.show_fto_sgst { (right,) } else { () },
      ..if data.show_fto_sd { (right,) } else { () },
      right,
    )
    #table(
      columns: fto_cols,
      align: fto_align,
      stroke: 0.65pt + black,
      fill: none,
      inset: (x: 3.5pt, y: 3.5pt),
      table.header(
        repeat: true,
        [*SL NO.*],
        [*FTO NO.*],
        [*GROSS*],
        ..if data.show_fto_it { ([*IT*],) } else { () },
        ..if data.show_fto_cess { ([*CESS*],) } else { () },
        ..if data.show_fto_cgst { ([*CGST*],) } else { () },
        ..if data.show_fto_sgst { ([*SGST*],) } else { () },
        ..if data.show_fto_sd { ([*SD*],) } else { () },
        [*NET AMOUNT*],
      ),
      ..data.ftos.map(f => (
        [#f.sl_no],
        [#f.fto_no],
        [#f.gross_amount_inr],
        ..if data.show_fto_it { ([#f.it_inr],) } else { () },
        ..if data.show_fto_cess { ([#f.cess_inr],) } else { () },
        ..if data.show_fto_cgst { ([#f.cgst_inr],) } else { () },
        ..if data.show_fto_sgst { ([#f.sgst_inr],) } else { () },
        ..if data.show_fto_sd { ([#f.sd_inr],) } else { () },
        [#f.net_amount_inr],
      )).flatten(),
      [],
      [*TOTAL*],
      [*#data.fto_total_gross_inr*],
      ..if data.show_fto_it { ([*#data.fto_total_it_inr*],) } else { () },
      ..if data.show_fto_cess { ([*#data.fto_total_cess_inr*],) } else { () },
      ..if data.show_fto_cgst { ([*#data.fto_total_cgst_inr*],) } else { () },
      ..if data.show_fto_sgst { ([*#data.fto_total_sgst_inr*],) } else { () },
      ..if data.show_fto_sd { ([*#data.fto_total_sd_inr*],) } else { () },
      [*#data.fto_total_net_inr*],
    )
  ] else [
    #table(
      columns: (50pt, 1fr, 105pt),
      align: (right, left, right),
      stroke: 0.65pt + black,
      fill: none,
      inset: (x: 5pt, y: 3.5pt),
      table.header(
        repeat: true,
        [*SL NO.*], [*FTO NO.*], [*FTO AMOUNT*],
      ),
      ..data.ftos.map(f => (
        [#f.sl_no],
        [#f.fto_no],
        [#f.gross_amount_inr],
      )).flatten(),
      [], [*TOTAL*], [*#data.fto_total_gross_inr*],
    )
  ]
]

#v(4pt)
#if data.deductions_present and not data.show_fto_deductions [
  #table(
    columns: (1fr, 105pt),
    align: (left, right),
    stroke: 0.65pt + black,
    fill: none,
    inset: (x: 5pt, y: 2.5pt),
    ..data.deductions.map(d => (
      [#d.label],
      [#d.amount_inr],
    )).flatten(),
    [*Net Payable*], [*#data.net_amount_inr*],
  )
  #v(2pt)
]
#block(breakable: false, width: 100%)[
  #if data.deductions_present [
    #par(justify: false)[Net Amount: #data.net_amount_words]
    #par(justify: false)[Gross Amount: #data.total_amount_words]
  ] else [
    #par(justify: false)[#data.total_amount_words]
  ]
  #v(28pt)
  #align(right)[
    #box(width: 210pt)[
      #align(center)[
        #set par(leading: 0.45em, justify: false)
        *#data.ddo_designation* \
        #if data.signature_office_name != "" [*#data.signature_office_name*] else [*#data.office_name*]
      ]
    ]
  ]
]
