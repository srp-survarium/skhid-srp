package survarium.menu
{
   import flash.display.Sprite;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import flash.utils.Dictionary;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonBarEvent;
   import scaleform.clik.events.ButtonEvent;
   import survarium.controls.Message;
   
   public class ActionMenu extends UIComponent
   {
      
      public var background:Sprite;
      
      public var menu_buttons:ButtonBar;
      
      public var btn_close:Button;
      
      public var label:TextField;
      
      protected var _actions:Dictionary = new Dictionary();
      
      protected var _current_action:String = "";
      
      public function ActionMenu()
      {
         super();
         this.btn_close.addEventListener(ButtonEvent.CLICK,this.onClose);
      }
      
      public function setData(param1:Array) : void
      {
         this.menu_buttons.dataProvider = new DataProvider(param1);
         this.menu_buttons.height = param1.length * 39;
         this.background.height = this.menu_buttons.height + this.menu_buttons.y + 5;
      }
      
      public function simButton(param1:uint) : void
      {
         ExternalInterface.call("menu_button",this.menu_buttons.dataProvider[param1].action);
      }
      
      override protected function configUI() : void
      {
         this.menu_buttons.dataProvider = new DataProvider([{
            "label":"назад",
            "action":"close"
         },{
            "label":"настройки",
            "action":"settings"
         },{
            "label":"logout",
            "action":"logoout"
         },{
            "label":"выход в виндовс",
            "action":"exit"
         }]);
         this._actions["close"] = this.closeMe;
         this._actions["settings"] = this.showSettings;
         this._actions["logoout"] = this.logout;
         this._actions["exit_to_os"] = this.exitGame;
         this._actions["leave_match"] = this.exitBattle;
         this.menu_buttons.addEventListener(ButtonBarEvent.BUTTON_SELECT,this.takeAction);
      }
      
      protected function onClose() : void
      {
         ExternalInterface.call("menu_button","back");
      }
      
      protected function takeAction(param1:ButtonBarEvent) : void
      {
         var _loc2_:String = this.menu_buttons.dataProvider[param1.index].action;
         this._current_action = _loc2_;
         trace("button pressed:",param1.index,this.menu_buttons.dataProvider[param1.index].action,this._actions[_loc2_]);
         if(this._actions[_loc2_] is Function)
         {
            trace("555");
            this._actions[_loc2_]();
         }
         else
         {
            trace("lll");
            ExternalInterface.call("menu_button",_loc2_);
         }
         this.menu_buttons.selectedIndex = -1;
      }
      
      protected function exitBattle() : void
      {
         Message.showMessage(1,"apply",{
            "text":Settings.get_label("exit_match_confirm_text"),
            "label_ok":Settings.get_label("exit_match_confirm_accept"),
            "label_cancel":Settings.get_label("exit_match_confirm_cancel"),
            "onYes":this.action_accept
         });
      }
      
      protected function closeMe() : void
      {
         trace("HIDE MENU");
         ExternalInterface.call("hide_menu");
      }
      
      protected function showSettings() : void
      {
         parent["show_settings"](true);
      }
      
      protected function logout() : void
      {
         ExternalInterface.call("logout");
      }
      
      protected function exitGame() : void
      {
         Message.showMessage(1,"apply",{
            "text":Settings.get_label("exit_game_confirm_text"),
            "label_ok":Settings.get_label("exit_game_confirm_accept"),
            "label_cancel":Settings.get_label("exit_game_confirm_cancel"),
            "onYes":this.action_accept
         });
      }
      
      protected function action_accept() : void
      {
         ExternalInterface.call("menu_button",this._current_action);
      }
   }
}

