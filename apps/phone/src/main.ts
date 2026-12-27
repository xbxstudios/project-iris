// The phone side of the protocol in crates/iris-core/src/protocol.rs. This is where the page starts.
// The other files need each other. So while they load, they may only use page.ts, and the rest inside functions.
import { standalone } from './page'
import { claim, guide, pair, ready } from './pairing'
import { ended } from './session'

const token = location.pathname.match(/^\/pair\/([0-9a-f]+)$/)?.[1],
  // How the page was opened through an install link. The server fills it in.
  home = document.body.dataset.home
if (token)
  pair(token).catch(() =>
    ended("Can't reach your PC", 'Check that the phone is on the same network, then scan the code again.'),
  )
else if (home === 'claim')
  claim().catch(() => ended("Can't reach your PC", 'Check that the phone is on the same network.', 'Try again'))
else if (home === 'known' && !standalone) guide()
else ready()
