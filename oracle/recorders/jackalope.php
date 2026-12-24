<?php
// Records what jackalope/jackalope answers for tests/scenarios.rs.
//
// A scenario is a list of steps: "variable = target.method" and the
// arguments. An argument "$name" is a variable. After each step the
// recorder writes the answer and the calls of the transport.

const SOURCES = [
    '/work/upstream/phpcr/phpcr/src/',
    '/work/upstream/phpcr/phpcr-utils/src/',
    '/work/upstream/jackalope/jackalope/src/',
];

spl_autoload_register(static function (string $class): void {
    foreach (SOURCES as $source) {
        $file = $source.str_replace('\\', '/', $class).'.php';
        if (is_file($file)) {
            require $file;

            return;
        }
    }
});

require __DIR__.'/lib/memory_transport.php';

date_default_timezone_set('UTC');
error_reporting(\E_ALL & ~\E_WARNING & ~\E_DEPRECATED & ~\E_NOTICE);

use Jackalope\Factory;
use Jackalope\Observation\Event;
use Jackalope\Repository;
use Jackalope\Session;
use PHPCR\ItemVisitorInterface;
use PHPCR\ItemInterface;
use PHPCR\Lock\LockInterface;
use PHPCR\NodeInterface;
use PHPCR\NodeType\ItemDefinitionInterface;
use PHPCR\NodeType\NodeTypeDefinitionInterface;
use PHPCR\Observation\EventJournalInterface;
use PHPCR\PropertyInterface;
use PHPCR\Query\QueryInterface;
use PHPCR\Query\RowInterface;
use PHPCR\SimpleCredentials;

const TEXT = JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_LINE_TERMINATORS | JSON_INVALID_UTF8_SUBSTITUTE;

function stream(string $text)
{
    $stream = fopen('php://memory', 'rwb+');
    fwrite($stream, $text);
    rewind($stream);

    return $stream;
}

/** Whether the value is a list of items, and not one of the objects. */
function is_items(mixed $value): bool
{
    return $value instanceof ArrayObject
        || $value instanceof Iterator && !$value instanceof RowInterface && !$value instanceof EventJournalInterface;
}

function item_path(ItemInterface $item): string
{
    try {
        return $item->getPath();
    } catch (Throwable $e) {
        return '!'.$e::class;
    }
}

function show(mixed $value): string
{
    return match (true) {
        null === $value => 'null',
        is_bool($value), is_float($value) => strtolower(var_export($value, true)),
        is_int($value) => (string) $value,
        is_string($value) => json_encode($value, TEXT),
        is_resource($value) => 'Stream('.show(stream_get_contents($value, -1, 0)).')',
        is_array($value) => show_array($value),
        $value instanceof DateTimeInterface => 'Date('.$value->format('Y-m-d\TH:i:s.vP').')',
        $value instanceof NodeInterface => 'Node('.item_path($value).')',
        $value instanceof PropertyInterface => 'Property('.item_path($value).')',
        $value instanceof NodeTypeDefinitionInterface => 'NodeType('.$value->getName().')',
        $value instanceof ItemDefinitionInterface => 'Definition('.$value->getName().')',
        $value instanceof LockInterface => 'Lock('.$value->getLockToken().')',
        $value instanceof QueryInterface => 'Query('.$value->getStatement().')',
        $value instanceof RowInterface => 'Row('.show($value->getValues()).')',
        $value instanceof Event => 'Event('.show([
            $value->getType(), $value->getPath(), $value->getUserID(), $value->getIdentifier(),
            $value->getInfo(), $value->getUserData(), $value->getDate(),
        ]).')',
        default => 'Object',
    };
}

function show_array(array $values): string
{
    // An iterator with numbers as keys can have gaps in them.
    if (array_filter(array_keys($values), 'is_int') === array_keys($values)) {
        return '['.implode(', ', array_map('show', $values)).']';
    }
    $parts = [];
    foreach ($values as $key => $value) {
        $parts[] = "$key: ".show($value);
    }

    return '{'.implode(', ', $parts).'}';
}

/** Visits the items and lists their paths. */
final class PathVisitor implements ItemVisitorInterface
{
    public array $paths = [];

    public function visit(ItemInterface $item): void
    {
        $this->paths[] = $item->getPath();
    }
}

final class Scenario
{
    private MemoryTransport $transport;
    private Repository $repository;
    private array $variables = [];
    private array $ids = [];

    public function __construct(array $options)
    {
        $factory = new Factory();
        $this->transport = new MemoryTransport($factory);
        $this->repository = new Repository($factory, $this->transport, $options);
        $this->variables['repository'] = $this->repository;
        $this->login('session', 'admin', null);
    }

    private function login(string $name, string $user, ?string $workspace): void
    {
        $credentials = new SimpleCredentials($user, 'password');
        $credentials->setAttribute('color', 'blue');
        $session = $this->repository->login($credentials, $workspace);
        $this->variables[$name] = $session;
        $this->variables['workspace'] = $session->getWorkspace();
    }

    private function argument(mixed $argument): mixed
    {
        if (is_string($argument) && str_starts_with($argument, '$')) {
            return $this->variables[substr($argument, 1)];
        }
        if (!is_array($argument)) {
            return $argument;
        }
        if (isset($argument['date'])) {
            return new DateTime($argument['date']);
        }
        if (isset($argument['stream'])) {
            return stream($argument['stream']);
        }
        if (isset($argument['file'])) {
            file_put_contents('/tmp/import.xml', $argument['file']);

            return '/tmp/import.xml';
        }

        return array_map($this->argument(...), $argument);
    }

    private function call(string $target, string $method, array $arguments): mixed
    {
        switch ("$target.$method") {
            case 'new.session':
                $this->login(...$arguments);

                return null;
            case 'new.stream':
                return $arguments[0];
            case 'transport.rows':
                $this->transport->rows = array_map(
                    static fn (array $row) => array_map(
                        static fn (array $column) => [
                            'dcr:name' => $column[0],
                            'dcr:value' => $column[1],
                        ] + (isset($column[2]) ? ['dcr:selectorName' => $column[2]] : []),
                        $row
                    ),
                    $arguments[0]
                );

                return null;
            case 'transport.events':
                $this->transport->events = $arguments[0];

                return null;
            case 'transport.permissions':
                $this->transport->permissions = $arguments[0];

                return null;
            case 'transport.fetchDepth':
                $this->transport->setFetchDepth($arguments[0]);

                return null;
            case 'transport.dump':
                return array_map(
                    static fn (array $node) => array_map(static fn (array $property) => $property[1], $node),
                    $this->transport->nodes
                );
        }
        $object = $this->variables[$target];
        if (is_resource($object)) {
            return stream_get_contents($object, -1, 0);
        }
        if (is_array($object)) {
            return array_values($object)[(int) $method];
        }
        if ('accept' === $method) {
            $visitor = new PathVisitor();
            $object->accept($visitor);

            return $visitor->paths;
        }
        if ('iterate' === $method) {
            return iterator_to_array($object);
        }

        return $object->$method(...$arguments);
    }

    /** The same text for each run. */
    private function normal(string $text): string
    {
        $text = preg_replace('/20(2[4-9]|[3-9]\d)-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?([+-]\d\d:\d\d|Z)/', 'NOW', $text);
        $text = preg_replace('/\b(my:hint|my:|jcr:)\d+/', '$1RANDOM', $text);
        $text = str_replace('/tmp/import.xml', 'FILE', $text);

        return preg_replace_callback(
            '/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/',
            fn (array $match) => 'uuid'.($this->ids[$match[0]] ??= count($this->ids) + 1),
            $text
        );
    }

    public function step(string $command, array $arguments): array
    {
        [$variable, $call] = str_contains($command, ' = ') ? explode(' = ', $command) : [null, $command];
        [$target, $method] = explode('.', $call);
        $this->transport->log = [];
        try {
            $value = $this->call($target, $method, array_map($this->argument(...), $arguments));
            if (is_items($value)) {
                $value = iterator_to_array($value);
            }
            if (null !== $variable) {
                $this->variables[$variable] = $value;
            }
            $answer = show($value);
        } catch (Throwable $e) {
            $answer = 'throws '.$e::class.': '.$e->getMessage();
        }

        return [
            'step' => $command,
            'arguments' => $arguments,
            'answer' => $this->normal($answer),
            'log' => array_map($this->normal(...), $this->transport->log),
        ];
    }
}

$out = [];
foreach (require __DIR__.'/lib/scenarios.php' as $name => $steps) {
    $options = [];
    if (is_array($steps['options'] ?? null)) {
        $options = $steps['options'];
        unset($steps['options']);
    }
    $scenario = new Scenario($options);
    $out[$name] = ['options' => (object) $options, 'steps' => []];
    foreach ($steps as $step) {
        $command = array_shift($step);
        $out[$name]['steps'][] = $scenario->step($command, $step);
    }
}
echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION | JSON_THROW_ON_ERROR), "\n";
