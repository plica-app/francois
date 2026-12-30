// The Claude folders to offer under the field (FR-5): a thin React wrapper around `folderAsker`.

import { useEffect, useState } from 'react';
import type { ProjectId } from '../../../contract/common';
import { cohorteFolders } from '../../lib/cohorte-api';
import { folderAsker, folderOffersKey, type FolderOffers } from './cohorte-folder';

export function useCohorteFolderOffers(projectId: ProjectId | null, cohorteDir: string | undefined, askable: boolean): FolderOffers {
  const key = folderOffersKey(projectId, cohorteDir);
  const [offers, setOffers] = useState<FolderOffers>({ key, looking: false, folders: [] });
  const [asker] = useState(() => folderAsker((id) => cohorteFolders({ projectId: id }), setOffers));
  useEffect(() => {
    asker.update({ projectId, cohorteDir, askable });
  }, [asker, projectId, cohorteDir, askable]);
  // The render before the effect must not show another project's offers.
  return offers.key === key ? offers : { key, looking: false, folders: [] };
}
