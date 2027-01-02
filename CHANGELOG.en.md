# Changelog

[中文](CHANGELOG.md) | English

## 0.1.0

The first public release of Miknah. A provider and a payer sign a standing service contract and pay by period; a judge is seated from the moment the contract is activated, and a dispute is settled by the claim types and rungs written into it. The contract and the money are in contracts on chain: there is no server, and nobody holds your money for you. The window and the command line do the same work. There are packages for macOS, Linux and Windows, and the interface is in Chinese and English.

### Signing

- **Templates and offers**: the provider fills in the text, the dues, the period, the deposit, the bond, the claim types and the candidate judges, and is told which fields are missing. An offer can name its payer or leave it open. Once signed, save it as a file and send it yourself.
- **Checking and activating**: the payer drags the offer file into the window. Its signatures and documents are checked first; then the payer goes through the terms, the attachments and the judge, picks a judge and activates. The sheet lists every sum that will be taken. A payer who does not want to send the transaction can sign a receipt and let the provider send it.
- **Drafting as the payer**: a payer can also write a draft first and give it to the provider to sign as an offer.
- **Re-signing**: when a judge changes prices, a payout address changes or an offer is about to expire, the offers affected are listed on one page. With **Re-sign offers automatically** on, those whose fees have not changed are signed again by themselves.

### Running a contract

- **Dues**: the periods that can be paid, across contracts, are on one page in order of due time; check the amount and pay. When the payer is late, the provider can draw the period from the deposit.
- **Amendments**: change the amounts, the deposit or the text while a contract runs. An amendment takes effect when it is registered after both sides sign, and any deposit to add or return is settled in the same transaction.
- **Ending and release**: either side can give notice to end a contract, and both can agree to an early release. On release, the money held is divided among the parties.
- **Companies**: a company can be a party; actions that need its vote are exported as proposals. This is turned on from the command line.

### Disputes

- **Claims and settlement**: file by a type listed in the contract; the other side pays in full, contests or offers to settle. The judge rules on one of the rungs in the terms and the contract pays accordingly. When a deadline passes and nobody has acted, either side can close the matter by the terms.
- **Judges and guilds**: the judge can be one person named in the contract or be drawn from a guild. When a judge resigns or does not take the case in time, another can be drawn.
- **Evidence and the dossier**: evidence is encrypted to the judge's receiving key before it is submitted, and the chain holds only its digest. The dossier is the full record of the contract up to that moment and can be checked offline.
- **Messages in a contract**: the two sides and the judge can write to each other and send files, encrypted. A message can be hidden from the judge, and messages can be picked and submitted as evidence.

### Identity, wallet and data

- **Changing keys**: if a key may have leaked, change to a new one, and contracts in progress go on with it. A change that was interrupted can be resumed, and messages sent before the change can still be read after it.
- **Wallet**: see balances and funds in transit on each chain; transfer, swap and bridge. With no ETH for fees, USDC can be swapped for some.
- **Backup and recovery**: a whole-machine backup is encrypted with a password of its own. An identity can also be recovered from its 12 words, and the figures of its contracts are read back from the chain.
- **Notifications**: the home page and the notifications page list what is waiting for you, and a system notification is sent when a deadline is near.
- **Export**: statements, contract documents and dossiers. If you have a complaint about a judge, a complaint file can be made to give to the guild.

### Networks, command line and AI apps

- **Chains**: Ethereum mainnet, OP Mainnet and Base, and the test networks Sepolia, OP Sepolia and Base Sepolia. Public nodes are set up for each, and you can use your own. The source of the standard contracts is verified on each chain's block explorer.
- **Command line** `miknah`: each action is one command and each answer is one line of JSON. A command that signs or sends shows the amounts first and sends only with `--send true`. Linux servers without a display have a package with the command line alone.
- **AI apps**: an app that supports MCP can look things up and act for you. Through the window, signing and sending wait for your approval; your passcode, private keys and recovery words are never given to it.

### Not verified yet

- **Mainnet**: no transaction has been sent on mainnet yet; try it with a small amount first. Whole contracts, from signing through payment, amendments, claims and rulings to release, with a key change on the way, have worked on public test networks, in builds made before this version was final. Changes made after that were checked only on a test chain on one machine.
- **Judges on mainnet**: judges accept and rule in [Galeed](https://github.com/kaptonia/galeed), whose current version takes Miknah contracts on the three test networks only. Judges on mainnet wait for Galeed's next stable release.
- **Windows**: installing, upgrading and removing were run by automated tests; nobody has opened and used the window yet.
- **Linux**: the window has not been opened and looked at yet; it has only been built and run through automated tests.
- **macOS**: the window was looked at page by page, but registering an amendment, **Withdraw** on the contract page, and **Collect** and **Transfer to the current key** in the wallet were checked by automated tests only.
- **Swapping and bridging**: not yet walked through against the live services.

### Known limits

- A signed offer cannot be withdrawn: the other side can activate it until it expires.
- You send the contract files to the other side yourself; Miknah does not. Both sides should use the same version.
- The macOS app is self-signed and not notarized by Apple, and the Linux and Windows packages are not signed. The Install section of the README says how to let them run.
- The macOS packages are for Apple silicon only, and the Linux and Windows packages with a window are for x86_64 only.
