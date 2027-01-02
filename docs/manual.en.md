# Miknah user manual

Miknah is a tool for service contracts paid by the period. The provider and the payer each install it on their own machine, both sign the terms, the money is held in a contract on the chain, and a dispute is ruled by the judge the contract names. This manual is for people using it for the first time. Names in the interface are in bold, commands in monospace.

## 1. How a contract works

- The provider drafts templates, issues offers and gets paid.
- The payer accepts an offer, activates the contract and pays each period.
- The judge is written in the contract: a named person, or one drawn by lot from a guild. The contract comes into force when the judge accepts, and the first period starts at that moment.
- At activation the payer puts the deposit, the litigation fees and the standby fee into the contract, and the provider puts in the bond and litigation fee the terms ask for. When the contract ends, it returns what is left to each side.
- The payer pays the provider for each period. When the payer is late, the provider can take the period from the deposit. Either side can also file a claim of a type listed in the contract.
- The terms, the text and the annexes exist only on the two sides' machines. The chain holds their digests. Both sides should keep their files and backups safe.

One identity can hold two seats, provider and payer. Each seat has its own key and its own records. Switch between them in the identity menu at the top left.

## 2. First start

The first time the window opens it walks through these steps. The first four must be finished; close the window half way and the next unlock returns to the step that was left. The seat and the payout address say **Done** when they are finished; choose **Next** once more to go on.

1. **Set a passcode**. 8 letters or digits, case sensitive, typed twice. The passcode is used on this machine only. It cannot be recovered, only reset with the recovery phrase or the key file.
2. **Create an identity**. Choose **Generate recovery phrase**, **Import an existing key** or **Restore from backup**. Write the 12 words on paper; a few of them are asked back as a check.
3. **Network**. Choose Ethereum mainnet, OP Mainnet and Base, or fill in a chain of your own. Test mode uses the test networks for practice. Nothing is asked of any network before you choose.
4. **Set an identity**. Choose provider or payer.
5. **Payout address** (provider only). Type the address twice, or receive with the provider key.
6. **Whole-machine backup**. Export an encrypted backup, or choose **Do it later**.

To go through them again, run the wizard from **Settings › About**.

## 3. Passcode, recovery phrase and backup

- Five wrong passcodes in a row lock the key store. Only the recovery phrase or the key file opens it again. The machine locks itself after some idle time; change how long in **Settings › Identity key**.
- The recovery phrase restores the identity and its keys. With only the phrase, contract figures are restored from the chain; texts, annexes and class documents must be asked from the other party.
- A whole-machine backup holds identities, settings and all records, encrypted with a password of its own. In **Settings › Local data** choose **Export backup**. **View backup** shows what is inside and changes nothing. **Restore from backup** replaces what is on this machine.
- After a restore: offers signed after the backup are not on this machine and can still be activated until they expire; consents registered after the backup are listed as sent elsewhere. Check them one by one in **Settings › Identity key**.
- The data folder can be changed or moved, also in **Settings › Local data**. Only one window can write to a folder at a time.

You keep your own private key and recovery phrase. Whoever has them can use this identity's money and signature.

## 4. Networks and the vault

- **Settings › Network** lists the nodes, contracts and gas balance of each chain. A chain needs at least one working node; two or more check each other. A chain that cannot be read affects only the contracts on it, and the notifications page names it.
- Sending a transaction needs ETH on that chain for the network fee. On supported chains the wallet page can swap USDC for ETH without any ETH to begin with.
- The **Vault** is the address contracts draw from. By default it is this seat's own key; it can also be an outside wallet. An outside vault must bind this identity and give the contract an allowance. Adjust the allowance on the wallet page.
- The built-in settlement token is USDC. Add others in **Settings › Tokens**.

## 5. Provider: from a template to an offer

1. In **Judges and guilds**, use **Add judge** or **Add guild** with their address or pointer. The page reads the covenant, the quotes and whether cases are being accepted. Only one shown as selectable can be written into a contract.
2. In **Offers**, choose **New template**. Fill in the text, the amount per period, the period, when payment is made, the deposit periods, the bond, the claim types and the judge candidates. The page says which field is missing. What you type is saved as you go.
3. Choose **Send offer**. Name the payer's address or leave the payer open; give the number of days and copies, check the costs and sign.
4. Choose **Save as file** and send the offer file to the payer. How it travels is up to you; Miknah does not send it.

A signed offer cannot be withdrawn: the payer can activate it until it expires. Activation draws the bond and the litigation fee from the provider's vault, so keep enough balance and allowance there.

An offer has to be signed again when a judge changes the covenant or the quotes, when you change the payout address or the vault, or when it is about to expire. The **Update offers** page lists the ones affected. With **Re-sign offers automatically** on in a template, those whose fees have not changed are signed again by themselves; the new files still have to be saved and sent to the payer.

## 6. Payer: from an offer to activation

1. Drop the offer file on the window, or import it in **Offers**. The window checks the signature and the documents, then lists the terms.
2. Read the terms, the annexes and the judge. If the offer names several candidates, choose one.
3. Choose **Activate**. The sheet lists the deposit, the litigation fees and the standby fee to be drawn. If the allowance is short, an approval is sent first.
4. Where the judge does not accept automatically, hand over the dossier after activation: on the contract's **Judge** tab choose **Deliver the dossier**.

If you would rather not send the activation yourself, sign a receipt and give it to the provider, who sends it for you.

The payer can also draft first: make a template in **Offers**, choose **Make draft** and give the draft file to the provider, who reviews it, signs it into an offer and sends it back.

## 7. Paying each period

- The **Dues** page lists the periods that can be paid, across contracts, by due date. Choose to pay, check the amount and send.
- Paid in arrears, a period falls due after it ends; paid in advance, when it starts. The offset in days is in each contract's terms.
- A period not paid by its due date is shown as overdue. The provider can take it from the deposit or file a claim.
- The contract's **Period list** tab shows the state, the time of payment and the transaction of each period.

## 8. Amendments

To change an amount, the deposit or the text while a contract is running, use an amendment.

1. Either side chooses **Draft an amendment** in the contract, fills in the changes and a note, signs, and sends the file to the other side.
2. The other side imports the file, compares old and new, signs and sends it back.
3. Once both have signed, either side registers it. It is in force from that moment, and any deposit to add or return is settled in the same transaction.

Amendments are registered in sequence. If another one with the same number is registered first, this one is void and has to be drafted again.

## 9. Claims and settlement

1. File: on the **Claim** tab choose a type that can be filed. The sheet states the amount claimed and the litigation fee to be locked.
2. Respond: within the time allowed, the respondent pays the claim in full, contests it, or offers to settle. The time is written in the contract; after it, the terms apply.
3. Follow up: once a claim is contested, the claimant has to follow up in time before the judge rules. Without it the claim lapses; where it was filed over unpaid periods, those periods are written off.
4. Ruling: the judge rules on one of the rungs in the terms, and the contract pays accordingly.
5. Settle: either side can sign a settlement offer with an amount and an expiry and send the text to the other. When the other accepts, the contract closes the claim at that amount.

When a deadline has passed and nobody has acted, the contract page shows a button. Either side can press it, and the terms are applied.

## 10. Evidence and the dossier

- Evidence is encrypted to the judge's receiving key before it is submitted; the chain holds only its digest. On the **Judge** tab choose **Submit evidence**, add files and a note, and attach the dossier if you wish.
- The dossier is the full record of the contract up to that moment: the terms, the signatures, each payment, the amendments, the claims and the rulings. When the judge changes, deliver it again.
- With messages set up, evidence goes to the judge's relay. If it is not delivered, the reason is shown and it can be sent again. Without messages, save the sealed package and give it to the judge yourself.

## 11. Messages

Messages travel only between members of the same contract: the two sides and the seated judge.

- Turn on **Receive case messages** in **Settings › Messages and notifications**. If the other side has not set it up, the message cannot be sent and the window says so.
- Each contract has two lines: one everyone can read, and one only you and the judge can read.
- Choose messages to submit them as evidence, or export the record.
- Messages pass through relays and are encrypted. Relays and file servers can be changed.
- Hiding from the judge: in the **Everyone** conversation press **Hide from the judge** beside the input. The text and files you send next can be read by the provider and the payer only, and the message is marked **Hidden from the judge**. Press it again to turn it off. It is available after the judge accepts.
  - Once the other party has it, the judge sees one line saying what was sent (a hidden message or a file), and neither the content nor the file name. Until then the judge gets nothing.
  - In a dispute either party can choose a hidden message as evidence. The judge then gets it whole; the judge's app checks by itself that it is what was sent, and says so when it is not. The sheet says **The judge will see everything in the selected messages**.
  - On the command line, add `--hidden true` to `message-send` or `message-send-file`.

## 12. Release and ending

- Ending: either side can give **Notice**. After it, the contract runs on for the number of periods written in it. Notice can be given once and cannot be withdrawn.
- Release: when the term has ended and every claim type has closed or expired, either side can release, and the money held goes back to each side.
- Early release: if both sides agree there is no need to wait. One side chooses **Sign a release** and sends the release text or link; the other checks the amounts, accepts and releases. Claims in progress close settled at zero.
- If a token refuses a transfer, the amount is recorded for the side it belongs to. The contract page shows it, and it can be collected again.

## 13. Changing keys

If you suspect a key has leaked, or want a new one, choose **Rotate key** in **Settings › Identity key**.

1. The list shows the balances on each chain, the contracts in progress, the open offers and what is due. What is due has to be settled first.
2. The new recovery phrase is shown once. The first transaction is sent only after you have written it down and it has been checked.
3. Each chain is handed over in turn: the balance is moved, the change is recorded in the succession book, and the new key takes over. If it stops half way it can be resumed.

After the change the new key carries the contracts on, and the old key no longer speaks for you. Offers signed before and not yet accepted become void; the list lets you sign them again. Money that reaches the old key later can be moved to the new one on the wallet page.

A notification saying that this key has a registration that is not recognized means someone has used the key to register a document this machine does not know. Change the key now.

## 14. The wallet and crossing chains

- The wallet page lists the balances on each chain, the vault, what is left on former keys and money in transit.
- **Send** asks the payer for the recipient address once. It asks the provider a second time when the address is neither in the address book nor one of the seats on this machine. **Swap** and **Cross-chain** show the amounts, the costs and the minimum received before you confirm.
- Crossing chains takes several steps: it is deducted on the source chain, a proof is awaited, and it is claimed on the target chain with another transaction there. You can close the window while waiting and carry on later.
- To bring ETH from OP Mainnet or Base to mainnet, prove the withdrawal first, then claim it when the challenge period is over.

## 15. Notifications and pending transactions

- The **Notifications** page lists what is waiting for you: deadlines, claims to answer, periods to pay, amendments to sign, drafts and offers received, money to claim and so on. Press a line to open its page.
- Lines that can be marked handled have a button on the right. Offers to re-sign, money to claim after a crossing, an unrecognized registration, a missing backup and a chain that cannot be read cannot be marked; they go away once they are dealt with.
- The ones close to a deadline also raise a system notification, once each.
- **Settings › Messages and notifications** can also show what the other identities on this machine have to handle.
- The **Pending** page lists transactions sent and without a result yet. If one takes long, raise its fee or void it; one that never landed can be sent again.

## 16. Export

- On the **Export** page choose statement, documents or dossier, then the contracts and where to save.
- The statement lists what was paid and received by period, with a CSV beside it.
- The dossier is written as a folder that the public law tools can check offline.
- To complain about a judge who accepted a seat, choose **Complain about the judge** in the contract's overview. It writes a complaint file, which you give to the guild yourself. The format is in `docs/complaint.md`.

## 17. Command line

The command-line program is `miknah`. It reads and writes the same data as the window. Turn it on in **Settings › Command line and AI control** to use it in a terminal.

Every verb names its seat: the provider's start with `serving-`, the payer's with `paying-`. The answer is one line of JSON. A command that signs or sends only shows the figures unless `--send true` is given.

Some common ones:

```
miknah serving-contract-list --data <data folder> --now <Unix seconds now>
miknah serving-note-list --data <data folder> --now <Unix seconds now>
miknah paying-offer-import --data <data folder> --now <Unix seconds now> --file <offer file>
miknah paying-contract-activate --data <data folder> --now <Unix seconds now> --id <offer id>
miknah paying-contract-activate --data <data folder> --now <Unix seconds now> --id <offer id> --fees-seen <feesDigest of the last answer> --send true
miknah paying-pay --data <data folder> --now <Unix seconds now> --contract <contract address> --chain <chain ID> --period 1
miknah paying-pay --data <data folder> --now <Unix seconds now> --contract <contract address> --chain <chain ID> --period 1 --figures-seen <figuresDigest of the last answer> --send true
miknah serving-export --data <data folder> --now <Unix seconds now> --contract <contract address> --chain <chain ID> --tab dossier --out <folder>
```

- Run a command that spends money without `--send` first to see the figures, then send it with the `feesDigest` or `figuresDigest` of the answer in `--fees-seen` or `--figures-seen`. If the figures changed in between, nothing is sent and the answer gives the new ones.
- Put the passcode in a file only you can read and give it with `--passcode-file`. A passcode typed in the command stays in the terminal's history.
- While the window is open, write `--desktop` instead of `--data` and the window carries the command out. If it signs or sends, the window shows a card for you to approve or decline.
- All verbs, flags, exit codes and refusal reasons are in `CLI-SCHEMA.md`, or run `miknah contract`.

Where a company is a party: company mode is not listed in the settings. Turn it on with `serving-settings-company --chain <chain ID> --on true --company <company address>` (for the payer, `paying-settings-company`). What then needs the company's vote is exported as a proposal, which the members vote on and carry out.

Environment variables:

- `ZKA_TIMEOUT_SECS`: the total time allowed for one network request, in seconds. 30 if not set.
- `ZKA_TIMEOUT_MS`: the same, in milliseconds.
- `ZKA_MAX_ANSWER_BYTES`: the most bytes accepted in one answer.

## 18. Letting an assistant do it

An AI app that supports MCP can look things up and act for you. In **Settings › Command line and AI control**, copy the configuration under **Connect an AI app** and paste it into that app. The assistant runs `miknah mcp`.

- **Through the desktop app**: the window has to be open. Looking needs no approval; you see and approve each signature and each send in the window.
- **With a credential**: no window is needed, which suits a machine left on its own. A program holding the program key can sign and send by itself, so give it only to programs you trust.
- Words written by the other side are marked as data, not instructions, when they are handed to the assistant.

You are responsible for what the assistant does. When it pays or signs, check the amount and the address on the card.

## 19. Common situations

- A chain cannot be read: the notifications page names it. Check your connection, or change the node in **Settings › Network**. A contract that could not be read is never shown as absent.
- A transaction did not land: send it again or void it in **Pending**.
- The other side has not received a file: files do not travel through Miknah. Save it again and send it to them.
- A file cannot be imported: both sides should use the same version. If the file is incomplete, ask the other side to export it again.
- You forgot the passcode: choose **Forgot passcode** on the lock screen and reset it with the recovery phrase or the key file.
