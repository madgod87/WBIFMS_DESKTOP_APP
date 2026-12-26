#let data = json("sanction_data.json")

#set page(
  paper: "a4",
  margin: (top: 15mm, bottom: 18mm, left: 13mm, right: 13mm),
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
  #text(size: 10.5pt, weight: "bold")[#underline[Subject: SANCTION ORDER.]]
]

#v(6pt)

#par(justify: true, first-line-indent: 2em, leading: 0.55em)[
  Sanction of #data.total_amount_plain (#data.total_amount_words) is given for the purpose as mentioned below from the Head of Account #data.hoa_accounting.
]

#v(6pt)
#par(justify: false)[Purpose: #data.emd_purpose_line]
#v(4pt)

#table(
  columns: (34pt, 1fr, 66pt, 66pt, 118pt, 74pt),
  align: (right, left, left, center, left, right),
  stroke: 0.65pt + black,
  fill: none,
  inset: (x: 3pt, y: 4pt),
  table.header(
    repeat: true,
    text(size: 8.5pt)[*SL. NO*],
    text(size: 8.5pt)[*AGENCY NAME*],
    text(size: 8.5pt)[*CHALLAN NO*],
    text(size: 8.5pt)[*CHALLAN DATE*],
    text(size: 8.5pt)[*GRN NUMBER*],
    text(size: 8.5pt)[*AMOUNT*],
  ),
  ..data.beneficiaries.map(b => (
    [#text(size: 9pt)[#b.sl_no]],
    [#text(size: 9pt)[#b.beneficiary_name]],
    [#text(size: 8.5pt)[#b.challan_no]],
    [#text(size: 8.5pt)[#b.challan_date]],
    [#text(size: 8.5pt)[#b.grn_number]],
    [#text(size: 9pt)[#b.amount_inr]],
  )).flatten(),
  [], [*#text(size: 9pt)[TOTAL]*], [], [], [], [*#text(size: 9pt)[#data.total_amount_inr]*],
)

#v(2pt)
#if data.deductions_present [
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
