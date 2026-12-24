<?php
// A transport that keeps the nodes in memory and logs what jackalope asks
// for. tests/memory_transport.rs is the same transport in Rust.

use Jackalope\FactoryInterface;
use Jackalope\Lock\Lock;
use Jackalope\Node;
use Jackalope\NodeType\NodeProcessor;
use Jackalope\NodeType\NodeTypeManager;
use Jackalope\NodeType\NodeTypeXmlConverter;
use Jackalope\Observation\Event;
use Jackalope\Observation\EventFilter;
use Jackalope\Query\Query;
use Jackalope\Transport\LockingInterface;
use Jackalope\Transport\NodeTypeManagementInterface;
use Jackalope\Transport\ObservationInterface;
use Jackalope\Transport\PermissionInterface;
use Jackalope\Transport\QueryInterface;
use Jackalope\Transport\TransactionInterface;
use Jackalope\Transport\VersioningInterface;
use Jackalope\Transport\WorkspaceManagementInterface;
use Jackalope\Transport\WritingInterface;
use PHPCR\CredentialsInterface;
use PHPCR\ItemNotFoundException;
use PHPCR\Lock\LockException;
use PHPCR\Lock\LockInterface;
use PHPCR\LoginException;
use PHPCR\NamespaceRegistryInterface;
use PHPCR\NodeInterface;
use PHPCR\NodeType\NoSuchNodeTypeException;
use PHPCR\NoSuchWorkspaceException;
use PHPCR\Observation\EventFilterInterface;
use PHPCR\PathNotFoundException;
use PHPCR\PropertyInterface;
use PHPCR\PropertyType;
use PHPCR\SessionInterface;
use PHPCR\Util\PathHelper;
use PHPCR\Version\VersionException;

final class MemoryTransport implements WritingInterface, VersioningInterface, LockingInterface, TransactionInterface, QueryInterface, PermissionInterface, NodeTypeManagementInterface, ObservationInterface, WorkspaceManagementInterface
{
    /** @var array<string, array<string, array{int, mixed}>> path to name to type and value */
    public array $nodes = ['/' => ['jcr:primaryType' => [PropertyType::NAME, 'nt:unstructured']]];
    public array $log = [];
    public array $rows = [];
    public array $events = [];
    public array $permissions = ['add_node', 'read', 'remove', 'set_property'];
    public array $workspaces = ['default', 'other'];
    private array $namespaces = ['my' => 'http://example.com/my'];
    private array $locks = [];
    private array $registered = [];
    private ?array $backup = null;
    private int $histories = 0;
    private int $fetchDepth = 0;
    private bool $autoLastModified = true;
    private ?NodeTypeManager $nodeTypeManager = null;

    public function __construct(private FactoryInterface $factory)
    {
    }

    private function log(string $method, mixed ...$arguments): void
    {
        $this->log[] = $method.'('.implode(', ', array_map('show', $arguments)).')';
    }

    public function getRepositoryDescriptors(): array
    {
        return [
            'jcr.repository.name' => 'memory',
            'option.transactions.supported' => true,
            'option.locking.supported' => true,
            'my.list' => ['a', 'b'],
        ];
    }

    public function getAccessibleWorkspaceNames(): array
    {
        return $this->workspaces;
    }

    public function login(?CredentialsInterface $credentials = null, ?string $workspaceName = null): string
    {
        if ('nobody' === $credentials?->getUserID()) {
            throw new LoginException('no such user');
        }
        $workspaceName ??= 'default';
        if (!in_array($workspaceName, $this->workspaces, true)) {
            throw new NoSuchWorkspaceException("no workspace $workspaceName");
        }

        return $workspaceName;
    }

    public function logout(): void
    {
        $this->log('logout');
    }

    public function getNamespaces(): array
    {
        return $this->namespaces;
    }

    private function children(string $path): array
    {
        $names = [];
        foreach (array_keys($this->nodes) as $child) {
            if ('/' !== $child && PathHelper::getParentPath($child) === $path) {
                $names[] = PathHelper::getNodeName($child);
            }
        }

        return $names;
    }

    private function data(string $path): stdClass
    {
        $data = new stdClass();
        foreach ($this->nodes[$path] as $name => [$type, $value]) {
            if (PropertyType::BINARY === $type) {
                $data->{":$name"} = is_array($value) ? array_map('strlen', $value) : strlen($value);
                continue;
            }
            $data->{$name} = $value;
            $data->{":$name"} = PropertyType::nameFromValue($type);
        }
        foreach ($this->children($path) as $name) {
            $data->{$name} = new stdClass();
        }

        return $data;
    }

    public function getNode(string $path): stdClass
    {
        $this->log('getNode', $path);
        if (!isset($this->nodes[$path])) {
            throw new ItemNotFoundException("no node at $path");
        }

        return $this->data($path);
    }

    public function getNodes(array $paths): array
    {
        $this->log('getNodes', array_values($paths));
        $found = [];
        foreach ($paths as $path) {
            if (isset($this->nodes[$path])) {
                $found[$path] = $this->data($path);
            }
        }

        return $found;
    }

    private function find(string $uuid): ?string
    {
        foreach ($this->nodes as $path => $properties) {
            if (($properties['jcr:uuid'][1] ?? null) === $uuid) {
                return $path;
            }
        }

        return null;
    }

    public function getNodesByIdentifier(array $identifiers): array
    {
        $this->log('getNodesByIdentifier', array_values($identifiers));
        $found = [];
        foreach ($identifiers as $uuid) {
            if (null !== $path = $this->find($uuid)) {
                $found[$path] = $this->data($path);
            }
        }

        return $found;
    }

    public function getProperty(string $path): stdClass
    {
        throw new ItemNotFoundException("no property at $path");
    }

    public function getNodeByIdentifier(string $uuid): stdClass
    {
        $path = $this->getNodePathForIdentifier($uuid);
        $data = $this->data($path);
        $data->{':jcr:path'} = $path;

        return $data;
    }

    public function getNodePathForIdentifier(string $uuid, ?string $workspace = null): string
    {
        $this->log('getNodePathForIdentifier', $uuid, $workspace);

        return $this->find($uuid) ?? throw new ItemNotFoundException("no node with id $uuid");
    }

    public function getBinaryStream(string $path)
    {
        $this->log('getBinaryStream', $path);
        $value = $this->nodes[PathHelper::getParentPath($path)][PathHelper::getNodeName($path)][1];

        return is_array($value) ? array_map('stream', $value) : stream($value);
    }

    private function referrers(string $path, ?string $name, int $wanted): array
    {
        $uuid = $this->nodes[$path]['jcr:uuid'][1] ?? null;
        $found = [];
        foreach ($this->nodes as $from => $properties) {
            foreach ($properties as $property => [$type, $value]) {
                if ($type === $wanted && in_array($uuid, (array) $value, true) && (null === $name || $name === $property)) {
                    $found[] = ('/' === $from ? '' : $from).'/'.$property;
                }
            }
        }

        return $found;
    }

    public function getReferences(string $path, ?string $name = null): array
    {
        return $this->referrers($path, $name, PropertyType::REFERENCE);
    }

    public function getWeakReferences(string $path, ?string $name = null): array
    {
        return $this->referrers($path, $name, PropertyType::WEAKREFERENCE);
    }

    public function setNodeTypeManager(NodeTypeManager $nodeTypeManager): void
    {
        $this->nodeTypeManager = $nodeTypeManager;
    }

    public function getNodeTypes(array $nodeTypes = []): array
    {
        $this->log('getNodeTypes', array_values($nodeTypes));
        $dom = new DOMDocument();
        $dom->load('/work/tests/data/nodetypes.xml');
        $types = (new NodeTypeXmlConverter($this->factory))->getNodeTypesFromXml($dom);
        $types = [...$types, ...$this->registered];
        if (!$nodeTypes) {
            return $types;
        }
        $found = array_values(array_filter($types, static fn ($type) => in_array($type['name'], $nodeTypes, true)));
        if (!$found) {
            throw new NoSuchNodeTypeException('no node type '.implode(', ', $nodeTypes));
        }

        return $found;
    }

    public function setFetchDepth(int $depth): void
    {
        $this->fetchDepth = $depth;
    }

    public function getFetchDepth(): int
    {
        return $this->fetchDepth;
    }

    public function setAutoLastModified(bool $autoLastModified): void
    {
        $this->autoLastModified = $autoLastModified;
    }

    public function getAutoLastModified(): bool
    {
        return $this->autoLastModified;
    }

    // Writing

    public function assertValidName($name): bool
    {
        return PathHelper::assertValidLocalName($name);
    }

    private function exists(string $path): void
    {
        if (!isset($this->nodes[$path])) {
            throw new PathNotFoundException("no node at $path");
        }
    }

    /** The paths of a node and of the nodes below it. */
    private function tree(string $path): array
    {
        return array_values(array_filter(
            array_map('strval', array_keys($this->nodes)),
            static fn ($node) => $node === $path || str_starts_with($node, $path.'/')
        ));
    }

    public function copyNode(string $srcAbsPath, string $destAbsPath, ?string $srcWorkspace = null): void
    {
        $this->log('copyNode', $srcAbsPath, $destAbsPath, $srcWorkspace);
        $this->exists($srcAbsPath);
        foreach ($this->tree($srcAbsPath) as $path) {
            $this->nodes[$destAbsPath.substr($path, strlen($srcAbsPath))] = $this->nodes[$path];
        }
    }

    public function cloneFrom(string $srcWorkspace, string $srcAbsPath, string $destAbsPath, bool $removeExisting): void
    {
        $this->log('cloneFrom', $srcWorkspace, $srcAbsPath, $destAbsPath, $removeExisting);
    }

    public function updateNode(Node $node, string $srcWorkspace): void
    {
        $this->log('updateNode', $node, $srcWorkspace);
    }

    public function moveNodes(array $operations): void
    {
        foreach ($operations as $operation) {
            $this->moveNodeImmediately($operation->srcPath, $operation->dstPath);
        }
    }

    public function moveNodeImmediately(string $srcAbsPath, string $dstAbsPath): void
    {
        $this->log('moveNode', $srcAbsPath, $dstAbsPath);
        $this->exists($srcAbsPath);
        foreach ($this->tree($srcAbsPath) as $path) {
            $this->nodes[$dstAbsPath.substr($path, strlen($srcAbsPath))] = $this->nodes[$path];
            unset($this->nodes[$path]);
        }
    }

    public function reorderChildren(Node $node): void
    {
        $this->log('reorderChildren', $node->getPath(), $node->getOrderCommands());
        $path = rtrim($node->getPath(), '/');
        foreach ($node->getNodeNames() as $name) {
            foreach ($this->tree("$path/$name") as $moved) {
                $properties = $this->nodes[$moved];
                unset($this->nodes[$moved]);
                $this->nodes[$moved] = $properties;
            }
        }
    }

    public function deleteNodes(array $operations): void
    {
        foreach ($operations as $operation) {
            $this->deleteNodeImmediately($operation->srcPath);
        }
    }

    public function deleteProperties(array $operations): void
    {
        foreach ($operations as $operation) {
            $this->deletePropertyImmediately($operation->srcPath);
        }
    }

    public function deleteNodeImmediately(string $path): void
    {
        $this->log('deleteNode', $path);
        $this->exists($path);
        foreach ($this->tree($path) as $node) {
            unset($this->nodes[$node]);
        }
    }

    public function deletePropertyImmediately(string $path): void
    {
        $this->log('deleteProperty', $path);
        unset($this->nodes[PathHelper::getParentPath($path)][PathHelper::getNodeName($path)]);
    }

    private function process(NodeInterface $node): array
    {
        if ($node->isNodeType('mix:versionable')) {
            // makeVersionable() sets what the node type asks for. This makes the uuid.
            $node->getIdentifier();

            return [];
        }
        $namespaces = $node->getSession()->getWorkspace()->getNamespaceRegistry();
        assert($namespaces instanceof NamespaceRegistryInterface);
        $list = [];
        foreach ($namespaces as $prefix => $uri) {
            $list[$prefix] = $uri;
        }

        return (new NodeProcessor('admin', new ArrayObject($list), $this->autoLastModified))->process($node);
    }

    public function storeNodes(array $operations): void
    {
        foreach ($operations as $operation) {
            if ($operation->node->isDeleted()) {
                $this->storeNode($operation->srcPath, $operation->node->getPropertiesForStoreDeletedNode());
                continue;
            }
            $added = $this->process($operation->node);
            $this->storeNode($operation->srcPath, $operation->node->getProperties());
            $this->storeNodes($added);
        }
    }

    private function storeNode(string $path, iterable $properties): void
    {
        $this->nodes[$path] ??= [];
        foreach ($properties as $property) {
            $this->storeProperty($path, $property);
        }
        $this->makeVersionable($path);
        $this->log('storeNode', $path, array_map(static fn ($property) => $property[1], $this->nodes[$path]));
    }

    private function storeProperty(string $path, PropertyInterface $property): void
    {
        $type = $property->getType();
        $value = match ($type) {
            PropertyType::BINARY => $property->getBinary(),
            PropertyType::BOOLEAN => $property->getBoolean(),
            PropertyType::LONG => $property->getLong(),
            PropertyType::DOUBLE => $property->getDouble(),
            default => $property->getString(),
        };
        if (PropertyType::BINARY === $type) {
            $value = is_array($value) ? array_map('stream_get_contents', $value) : stream_get_contents($value);
        }
        $this->nodes[$path][$property->getName()] = [$type, $value];
    }

    public function updateProperties(Node $node): void
    {
        $this->process($node);
        $path = $node->getPath();
        $changed = [];
        foreach ($node->getProperties() as $name => $property) {
            if ($property->isNew() || $property->isModified()) {
                $this->storeProperty($path, $property);
                $changed[$name] = $this->nodes[$path][$name][1];
            }
        }
        $this->makeVersionable($path);
        $this->log('updateProperties', $path, $changed);
    }

    public function registerNamespace(string $prefix, string $uri): void
    {
        $this->log('registerNamespace', $prefix, $uri);
        $this->namespaces[$prefix] = $uri;
    }

    public function unregisterNamespace(string $prefix): void
    {
        $this->log('unregisterNamespace', $prefix);
        unset($this->namespaces[$prefix]);
    }

    public function prepareSave(): void
    {
        $this->log('prepareSave');
    }

    public function finishSave(): void
    {
        $this->log('finishSave');
    }

    public function rollbackSave(): void
    {
        $this->log('rollbackSave');
    }

    // Versions

    private function makeVersionable(string $path): void
    {
        $node = &$this->nodes[$path];
        $mixins = $node['jcr:mixinTypes'][1] ?? [];
        if (!in_array('mix:versionable', $mixins, true) || isset($node['jcr:versionHistory'])) {
            return;
        }
        $id = 'h'.++$this->histories;
        $history = "/jcr:system/jcr:versionStorage/$id";
        $this->nodes += [
            '/jcr:system' => ['jcr:primaryType' => [PropertyType::NAME, 'rep:system']],
            '/jcr:system/jcr:versionStorage' => ['jcr:primaryType' => [PropertyType::NAME, 'rep:versionStorage']],
        ];
        $this->nodes[$history] = [
            'jcr:primaryType' => [PropertyType::NAME, 'nt:versionHistory'],
            'jcr:uuid' => [PropertyType::STRING, $id],
            'jcr:versionableUuid' => [PropertyType::STRING, $node['jcr:uuid'][1]],
        ];
        $this->nodes["$history/jcr:versionLabels"] = ['jcr:primaryType' => [PropertyType::NAME, 'nt:versionLabels']];
        $this->addVersion($history, 'jcr:rootVersion', [], []);
        $node['jcr:versionHistory'] = [PropertyType::REFERENCE, $id];
        $node['jcr:baseVersion'] = [PropertyType::REFERENCE, "$id-jcr:rootVersion"];
        $node['jcr:predecessors'] = [PropertyType::REFERENCE, ["$id-jcr:rootVersion"]];
        $node['jcr:isCheckedOut'] = [PropertyType::BOOLEAN, true];
    }

    private function addVersion(string $history, string $name, array $predecessors, array $frozen): void
    {
        $id = PathHelper::getNodeName($history);
        $this->nodes["$history/$name"] = [
            'jcr:primaryType' => [PropertyType::NAME, 'nt:version'],
            'jcr:uuid' => [PropertyType::STRING, "$id-$name"],
            'jcr:created' => [PropertyType::DATE, '2020-01-02T03:04:05.000+00:00'],
            'jcr:predecessors' => [PropertyType::REFERENCE, $predecessors],
            'jcr:successors' => [PropertyType::REFERENCE, []],
        ];
        $this->nodes["$history/$name/jcr:frozenNode"] = [
            'jcr:primaryType' => [PropertyType::NAME, 'nt:frozenNode'],
            'jcr:uuid' => [PropertyType::STRING, "$id-$name-frozen"],
        ] + $frozen;
    }

    public function checkinItem(string $path): string
    {
        $this->log('checkinItem', $path);
        $this->exists($path);
        $node = &$this->nodes[$path];
        if (!isset($node['jcr:versionHistory'])) {
            throw new VersionException("not versionable: $path");
        }
        $history = $this->find($node['jcr:versionHistory'][1]);
        $base = $this->find($node['jcr:baseVersion'][1]);
        $name = '1.'.(count($this->children($history)) - 2);
        $frozen = array_filter($node, static fn ($key) => !str_starts_with($key, 'jcr:'), ARRAY_FILTER_USE_KEY);
        $this->addVersion($history, $name, [$node['jcr:baseVersion'][1]], $frozen);
        $uuid = PathHelper::getNodeName($history)."-$name";
        $this->nodes[$base]['jcr:successors'][1][] = $uuid;
        $node['jcr:baseVersion'][1] = $uuid;
        $node['jcr:predecessors'][1] = [];
        $node['jcr:isCheckedOut'][1] = false;

        return "$history/$name";
    }

    public function checkoutItem(string $path): void
    {
        $this->log('checkoutItem', $path);
        $this->exists($path);
        $this->nodes[$path]['jcr:isCheckedOut'] = [PropertyType::BOOLEAN, true];
    }

    public function restoreItem(bool $removeExisting, string $versionPath, string $path): void
    {
        $this->log('restoreItem', $removeExisting, $versionPath, $path);
        $this->exists($versionPath);
        $keep = array_filter($this->nodes[$path], static fn ($key) => str_starts_with($key, 'jcr:'), ARRAY_FILTER_USE_KEY);
        $frozen = array_filter($this->nodes["$versionPath/jcr:frozenNode"], static fn ($key) => !str_starts_with($key, 'jcr:'), ARRAY_FILTER_USE_KEY);
        $keep['jcr:baseVersion'][1] = $this->nodes[$versionPath]['jcr:uuid'][1];
        $keep['jcr:isCheckedOut'][1] = false;
        $this->nodes[$path] = $keep + $frozen;
    }

    public function removeVersion(string $versionPath, string $versionName): void
    {
        $this->log('removeVersion', $versionPath, $versionName);
        $version = "$versionPath/$versionName";
        $this->exists($version);
        $uuid = $this->nodes[$version]['jcr:uuid'][1];
        $links = [$this->nodes[$version]['jcr:predecessors'][1], $this->nodes[$version]['jcr:successors'][1]];
        foreach ($this->nodes as &$properties) {
            foreach (['jcr:successors' => $links[1], 'jcr:predecessors' => $links[0]] as $name => $next) {
                $value = $properties[$name][1] ?? [];
                if (in_array($uuid, $value, true)) {
                    $properties[$name][1] = [...array_values(array_diff($value, [$uuid])), ...$next];
                }
            }
        }
        unset($properties);
        foreach ($this->tree($version) as $node) {
            unset($this->nodes[$node]);
        }
    }

    public function addVersionLabel(string $versionName, string $label, bool $moveLabel): void
    {
        $this->log('addVersionLabel', $versionName, $label, $moveLabel);
        $labels = PathHelper::getParentPath($versionName).'/jcr:versionLabels';
        if (isset($this->nodes[$labels][$label]) && !$moveLabel) {
            throw new VersionException("label exists: $label");
        }
        $this->nodes[$labels][$label] = [PropertyType::REFERENCE, $this->nodes[$versionName]['jcr:uuid'][1]];
    }

    public function removeVersionLabel(string $versionPath, string $label): void
    {
        $this->log('removeVersionLabel', $versionPath, $label);
        unset($this->nodes[PathHelper::getParentPath($versionPath).'/jcr:versionLabels'][$label]);
    }

    // Locks

    public function lockNode(string $absPath, bool $isDeep, bool $isSessionScoped, int $timeoutHint = PHP_INT_MAX, ?string $ownerInfo = null): LockInterface
    {
        $this->log('lockNode', $absPath, $isDeep, $isSessionScoped, $timeoutHint, $ownerInfo);
        if ($this->isLocked($absPath)) {
            throw new LockException("already locked: $absPath");
        }
        $this->locks[$absPath] = $isDeep;
        $lock = new Lock();
        $lock->setLockOwner($ownerInfo ?? 'admin');
        $lock->setIsDeep($isDeep);
        $lock->setNodePath($absPath);
        $lock->setLockToken("token:$absPath");
        $lock->setIsSessionScoped($isSessionScoped);
        $lock->setIsLockOwningSession(true);
        $lock->setExpireTime(PHP_INT_MAX === $timeoutHint ? null : time() + $timeoutHint);

        return $lock;
    }

    public function isLocked(string $absPath): bool
    {
        foreach ($this->locks as $path => $deep) {
            if ($path === $absPath || $deep && str_starts_with($absPath, "$path/")) {
                return true;
            }
        }

        return false;
    }

    public function unlock(string $absPath, string $lockToken): void
    {
        $this->log('unlock', $absPath, $lockToken);
        unset($this->locks[$absPath]);
    }

    // Transactions

    public function beginTransaction(): ?string
    {
        $this->log('beginTransaction');
        $this->backup = $this->nodes;

        return 'token';
    }

    public function commitTransaction(): void
    {
        $this->log('commitTransaction');
        $this->backup = null;
    }

    public function rollbackTransaction(): void
    {
        $this->log('rollbackTransaction');
        $this->nodes = $this->backup;
    }

    public function setTransactionTimeout(int $seconds): void
    {
        $this->log('setTransactionTimeout', $seconds);
    }

    // Queries

    public function query(Query $query): array
    {
        $this->log('query', $query->getLanguage(), $query->getStatement(), $query->getLimit(), $query->getOffset());

        return $this->rows;
    }

    public function getSupportedQueryLanguages(): array
    {
        return ['JCR-SQL2', 'JCR-JQOM'];
    }

    public function getPermissions(string $path): array
    {
        $this->log('getPermissions', $path);

        return $this->permissions;
    }

    public function registerNodeTypes(array $types, bool $allowUpdate): void
    {
        foreach ($types as $type) {
            $this->log('registerNodeTypes', $type->getName(), $type->getDeclaredSupertypeNames(), $allowUpdate);
            $this->registered[] = [
                'name' => $type->getName(),
                'isAbstract' => $type->isAbstract(),
                'isMixin' => $type->isMixin(),
                'isQueryable' => $type->isQueryable(),
                'hasOrderableChildNodes' => $type->hasOrderableChildNodes(),
                'primaryItemName' => $type->getPrimaryItemName(),
                'declaredSuperTypeNames' => $type->getDeclaredSupertypeNames(),
                'declaredPropertyDefinitions' => [],
                'declaredNodeDefinitions' => [],
            ];
        }
    }

    // Events

    public function getEvents(int $date, EventFilterInterface $filter, SessionInterface $session)
    {
        $this->log('getEvents', $date);
        $events = [];
        foreach ($this->events as $data) {
            if ($data['at'] < $date) {
                continue;
            }
            $event = new Event($this->factory, $this->nodeTypeManager);
            $event->setType($data['type']);
            $event->setPath($data['path']);
            $event->setDate($data['at']);
            $event->setUserId($data['user']);
            $event->setIdentifier($data['identifier'] ?? null);
            $event->setUserData($data['userData'] ?? null);
            foreach ($data['info'] ?? [] as $key => $value) {
                $event->addInfo($key, $value);
            }
            $event->setPrimaryNodeTypeName($data['primary'] ?? 'nt:unstructured');
            $event->setMixinNodeTypeNames($data['mixins'] ?? []);
            assert($filter instanceof EventFilter);
            if ($filter->match($event)) {
                $events[] = $event;
            }
        }

        return new ArrayIterator($events);
    }

    public function setUserData(?string $userData): void
    {
        $this->log('setUserData', $userData);
    }

    public function createWorkspace(string $name, ?string $srcWorkspace = null): void
    {
        $this->log('createWorkspace', $name, $srcWorkspace);
        $this->workspaces[] = $name;
    }

    public function deleteWorkspace(string $name): void
    {
        $this->log('deleteWorkspace', $name);
        $this->workspaces = array_values(array_diff($this->workspaces, [$name]));
    }
}
