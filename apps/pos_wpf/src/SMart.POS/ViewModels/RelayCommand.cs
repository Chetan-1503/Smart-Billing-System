using System.Windows.Input;

namespace SMart.POS.ViewModels;

public sealed class RelayCommand : ICommand
{
    private readonly Func<Task>? _asyncAction;
    private readonly Action? _action;
    private readonly Func<bool>? _canExecute;

    public RelayCommand(Action execute, Func<bool>? canExecute = null)
    {
        _action = execute;
        _canExecute = canExecute;
    }

    public RelayCommand(Func<Task> asyncExecute, Func<bool>? canExecute = null)
    {
        _asyncAction = asyncExecute;
        _canExecute = canExecute;
    }

    public event EventHandler? CanExecuteChanged;

    public bool CanExecute(object? parameter) => _canExecute?.Invoke() ?? true;

    public async void Execute(object? parameter)
    {
        if (_asyncAction is not null)
        {
            await _asyncAction();
        }
        else
        {
            _action?.Invoke();
        }
    }

    public void RaiseCanExecuteChanged() => CanExecuteChanged?.Invoke(this, EventArgs.Empty);
}

public sealed class ParameterRelayCommand : ICommand
{
    private readonly Action<object?> _execute;

    public ParameterRelayCommand(Action<object?> execute) => _execute = execute;

<<<<<<< HEAD
    public event EventHandler? CanExecuteChanged;
=======
    public event EventHandler? CanExecuteChanged
    {
        add => System.Windows.Input.CommandManager.RequerySuggested += value;
        remove => System.Windows.Input.CommandManager.RequerySuggested -= value;
    }
>>>>>>> version-2

    public bool CanExecute(object? parameter) => true;

    public void Execute(object? parameter) => _execute(parameter);
}