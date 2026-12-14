package
{
   import flash.display.Bitmap;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.KeyboardEvent;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import flash.utils.setTimeout;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.CheckBox;
   import scaleform.clik.controls.TextInput;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.ComponentEvent;
   import scaleform.clik.layout.Layout;
   import scaleform.clik.layout.LayoutData;
   import scaleform.gfx.FocusManager;
   import survarium.controls.Message;
   import survarium.controls.SrvTextInput;
   import survarium.data.LocalizationData;
   import survarium.messages.MessageApply;
   import survarium.messages.MessageEULA;
   
   public class LoginMenu extends MovieClip
   {
      
      public var login_str:TextField;
      
      public var password_str:TextField;
      
      public var status:TextField;
      
      public var status_str:TextField;
      
      public var registration_str:TextField;
      
      public var login_input:SrvTextInput;
      
      public var password_input:SrvTextInput;
      
      public var sign_in_btn:Button;
      
      public var exit_btn:Button;
      
      public var save_checkbox:CheckBox;
      
      public function LoginMenu()
      {
         var format1:TextFormat;
         var format2:TextFormat;
         var back:Bitmap;
         var spr:MovieClip;
         var layout:Layout;
         var onMo:Function = null;
         var sign_in_button_clicked:Function = null;
         var onKeyDownK:Function = null;
         var exit_button_clicked:Function = null;
         var callExit:Function = null;
         var try_enter_pass:Function = null;
         var clearPass:Function = null;
         var selectAll:Function = null;
         super();
         onMo = function():void
         {
            FocusManager.moveFocus("tab");
         };
         sign_in_button_clicked = function(e:ButtonEvent):void
         {
            ExternalInterface.call("sign_in_button_clicked",login_input.text,password_input.text);
         };
         onKeyDownK = function(e:KeyboardEvent):void
         {
            if(e.keyCode == 27)
            {
               if(Message.isAnyMessage() != -1)
               {
                  Message.close(Message.isAnyMessage());
               }
               else
               {
                  exit_button_clicked();
               }
            }
         };
         exit_button_clicked = function(e:ButtonEvent = null):void
         {
            Message.showMessage(4,"ask",{
               "text":LocalizationData.getName("exit_game_confirm_text"),
               "onYes":callExit,
               "label_ok":LocalizationData.getName("exit_game_confirm_accept"),
               "label_cancel":LocalizationData.getName("exit_game_confirm_cancel")
            });
         };
         callExit = function():void
         {
            ExternalInterface.call("exit_button_clicked");
         };
         try_enter_pass = function(e:KeyboardEvent):void
         {
            e.preventDefault();
            if(e.keyCode == 13 && sign_in_btn.enabled)
            {
               sign_in_button_clicked(null);
            }
         };
         clearPass = function():void
         {
            password_input.text = "";
         };
         selectAll = function(e:Event):void
         {
            var tx:TextInput = e.currentTarget as TextInput;
            if(Boolean(tx.focused))
            {
               tx.textField.setSelection(0,tx.length);
            }
         };
         format1 = new TextFormat("Arial",18,16777215);
         format2 = new TextFormat("Arial",14,16777215);
         back = new Bitmap(new LoginBackground());
         back.x += -560;
         back.y += -320;
         addChild(back);
         this.exit_btn = new ButtonCloseWindow2();
         addChild(this.exit_btn);
         this.exit_btn.x = 1286;
         this.exit_btn.y = -291;
         this.save_checkbox = new CheckBoxSkinned();
         addChild(this.save_checkbox);
         this.save_checkbox.x = 268;
         this.save_checkbox.y = 523;
         this.sign_in_btn = new SrvLoginButton();
         addChild(this.sign_in_btn);
         this.sign_in_btn.x = 297;
         this.sign_in_btn.y = 542;
         this.login_str = new TextField();
         this.login_str.defaultTextFormat = format1;
         this.login_str.mouseEnabled = false;
         addChild(this.login_str);
         this.login_str.x = 176;
         this.login_str.y = 454;
         this.password_str = new TextField();
         this.password_str.defaultTextFormat = format1;
         this.password_str.mouseEnabled = false;
         addChild(this.password_str);
         this.password_str.x = 176;
         this.password_str.y = 491;
         this.login_input = new EnterTextArea();
         this.login_input.width = 264;
         this.login_input.height = 27;
         this.login_input.maxChars = 120;
         addChild(this.login_input);
         this.login_input.x = 270;
         this.login_input.y = 450;
         this.password_input = new EnterTextArea();
         this.password_input.width = 264;
         this.password_input.height = 27;
         this.password_input.maxChars = 120;
         addChild(this.password_input);
         this.password_input.x = 270;
         this.password_input.y = 490;
         this.password_input.displayAsPassword = true;
         this.status_str = new TextField();
         this.status_str.defaultTextFormat = format2;
         this.status_str.mouseEnabled = false;
         addChild(this.status_str);
         this.status_str.x = 623;
         this.status_str.y = 546;
         this.status_str.width = 260;
         this.status_str.height = 21;
         this.status = new TextField();
         this.status.defaultTextFormat = format2;
         this.status.mouseEnabled = false;
         addChild(this.status);
         this.status.x = 539;
         this.status.y = 546;
         this.status.width = 90;
         this.status.height = 21;
         this.registration_str = new TextField();
         this.registration_str.defaultTextFormat = format1;
         this.registration_str.mouseEnabled = false;
         addChild(this.registration_str);
         this.registration_str.x = 541;
         this.registration_str.y = 454;
         this.registration_str.visible = false;
         this.status_str.autoSize = "left";
         spr = new MovieClip();
         addChild(spr);
         Message.initStage(spr as Sprite);
         Message.registerBackground(BackBlack);
         Message.registerMessage("ask",MessageApply);
         Message.registerMessage("eula",MessageEULA);
         FocusManager.setModalClip(this);
         FocusManager.moveFocus("tab");
         setTimeout(onMo,10);
         this.login_input.invalidate(InvalidationType.ALL);
         this.sign_in_btn.addEventListener(ButtonEvent.CLICK,sign_in_button_clicked);
         stage.addEventListener(KeyboardEvent.KEY_DOWN,onKeyDownK);
         this.exit_btn.addEventListener(ButtonEvent.CLICK,exit_button_clicked);
         this.login_input.addEventListener(KeyboardEvent.KEY_DOWN,try_enter_pass);
         this.password_input.addEventListener(KeyboardEvent.KEY_DOWN,try_enter_pass);
         LocalizationData.addButton(this.sign_in_btn,"login_label");
         LocalizationData.addTextField(this.status,"status_str");
         LocalizationData.addTextField(this.login_str,"login_str");
         LocalizationData.addTextField(this.password_str,"password_str");
         LocalizationData.addTextField(this.registration_str,"registration_str");
         LocalizationData.addButton(this.exit_btn,"exit");
         LocalizationData.addButton(this.save_checkbox,"save_password_str");
         spr.layoutData = new LayoutData();
         spr.layoutData.alignV = "top";
         spr.layoutData.alignH = "left";
         spr.layoutData.offsetV = 0;
         spr.layoutData.offsetH = 0;
         this.exit_btn.layoutData = new LayoutData();
         this.exit_btn.layoutData.alignV = "top";
         this.exit_btn.layoutData.alignH = "right";
         this.exit_btn.layoutData.offsetV = 20;
         this.exit_btn.layoutData.offsetH = -20;
         layout = new Layout();
         layout.tiedToStageSize = true;
         addChild(layout);
         this.login_input.textField.addEventListener(Event.CHANGE,clearPass);
         this.login_input.addEventListener(ComponentEvent.STATE_CHANGE,selectAll);
         this.password_input.addEventListener(ComponentEvent.STATE_CHANGE,selectAll);
      }
      
      private function agree_eula() : void
      {
         ExternalInterface.call("eula_agree_button_clicked",this.login_input.text,this.password_input.text);
      }
      
      private function disagree_eula() : void
      {
         ExternalInterface.call("eula_not_agree_button_clicked");
      }
      
      public function show_eula_wnd() : void
      {
         Message.showMessage(2,"eula",{
            "label_window":LocalizationData.getName("EULA_label"),
            "text":LocalizationData.getName("EULA"),
            "onYes":this.agree_eula,
            "onNo":this.disagree_eula,
            "label_ok":LocalizationData.getName("accept"),
            "label_ok":LocalizationData.getName("label_cancel")
         });
      }
      
      public function set_localization_data(value:Object) : void
      {
         LocalizationData.setData(value);
      }
   }
}

