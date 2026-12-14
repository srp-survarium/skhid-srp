package
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.KeyboardEvent;
   import scaleform.clik.layout.Layout;
   import scaleform.clik.layout.LayoutData;
   import survarium.controls.Message;
   import survarium.menu.ActionMenu;
   import survarium.menu.Settings;
   import survarium.messages.MessageApply;
   import survarium.messages.MessageReassign;
   
   public class MainMenu extends MovieClip
   {
      
      public var action_select:ActionMenu = new SrvActionMenu();
      
      public var settings_window:Settings = new SrvSettingsWndow();
      
      protected var layout:Layout;
      
      public function MainMenu()
      {
         super();
         this.init();
      }
      
      protected function init() : void
      {
         addChild(this.action_select);
         addChild(this.settings_window);
         this.settings_window.visible = false;
         var _loc1_:Sprite = new Sprite();
         stage.addChild(_loc1_);
         Message.initStage(_loc1_);
         Message.registerBackground(BackBlack);
         Message.registerMessage("apply",MessageApply);
         Message.registerMessage("reassign",MessageReassign);
         stage.addEventListener(KeyboardEvent.KEY_DOWN,this.onKeyDownK);
         this.setlayout();
      }
      
      public function show_settings(param1:Boolean) : void
      {
         if(param1)
         {
            this.settings_window.visible = true;
            this.action_select.visible = false;
         }
         else
         {
            this.settings_window.hide();
            this.action_select.visible = true;
         }
      }
      
      public function set_labels(param1:Array) : void
      {
         this.settings_window.setLabels(param1);
      }
      
      public function set_values(param1:uint, param2:Array, param3:Boolean = true) : void
      {
         this.settings_window.setValues(param1,param2,param3);
      }
      
      public function set_value(param1:uint, param2:uint, param3:Number, param4:Boolean = true) : void
      {
         this.settings_window.setValue(param1,param2,param3,param4);
      }
      
      public function set_data_provider(param1:uint, param2:uint, param3:Array) : void
      {
         this.settings_window.setDataProvider(param1,param2,param3);
      }
      
      public function set_settings(param1:uint, param2:Array) : void
      {
         this.settings_window.setSettings(param1,param2);
      }
      
      public function set_options(param1:Array) : void
      {
         this.action_select.setData(param1);
      }
      
      public function set_keybindings(param1:Array) : void
      {
         trace("settings_window",this.settings_window);
         this.settings_window.setKeybindings(param1);
      }
      
      public function set_keybind(param1:uint, param2:String, param3:Boolean = true) : void
      {
         this.settings_window.setKeybind(param1,param2,param3);
      }
      
      public function show_reassign_message(param1:String) : void
      {
         stage.focus = null;
         Message.showMessage(1,"reassign",{
            "text":param1,
            "label_ok":Settings.get_label("button_ok"),
            "label_cancel":Settings.get_label("button_cancel")
         },true);
      }
      
      public function end_keybind() : void
      {
         dispatchEvent(new Event(Event.CANCEL));
      }
      
      protected function setlayout() : void
      {
         this.action_select.layoutData = new LayoutData();
         this.action_select.layoutData.alignV = "center";
         this.action_select.layoutData.alignH = "center";
         this.action_select.layoutData.offsetV = 0;
         this.action_select.layoutData.offsetH = 0;
         this.settings_window.layoutData = new LayoutData();
         this.settings_window.layoutData.alignV = "center";
         this.settings_window.layoutData.alignH = "center";
         this.settings_window.layoutData.offsetV = 0;
         this.settings_window.layoutData.offsetH = 0;
         this.layout = new Layout();
         this.layout.tiedToStageSize = true;
         addChild(this.layout);
      }
      
      protected function onKeyDownK(param1:KeyboardEvent) : void
      {
         var _loc2_:MovieClip = null;
         if(param1.keyCode == 27)
         {
            _loc2_ = stage.getChildByName("screenAdjust") as MovieClip;
            if(Message.isAnyMessage() != -1)
            {
               Message.close(Message.isAnyMessage());
            }
            else if(Boolean(_loc2_) && _loc2_.visible)
            {
               _loc2_.btn_set_action();
            }
            else if(this.settings_window.visible)
            {
               this.show_settings(false);
            }
            else
            {
               this.action_select.simButton(0);
            }
         }
      }
   }
}

