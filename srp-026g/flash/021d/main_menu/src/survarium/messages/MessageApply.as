package survarium.messages
{
   import flash.display.BitmapData;
   import flash.display.Graphics;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import flash.filters.DropShadowFilter;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import flash.text.TextFormatAlign;
   import scaleform.clik.events.ButtonEvent;
   import survarium.controls.Message;
   
   public class MessageApply extends MessageAccept
   {
      
      protected var _patternSprite:Sprite = new Sprite();
      
      protected var _patternOverSprite:Sprite = new Sprite();
      
      protected var _pattern:BitmapData = new ContextPattern();
      
      protected const textOffset:uint = 32;
      
      protected const offset:uint = 23;
      
      protected const buttonsSpace:uint = 4;
      
      public var textField:TextField = new TextField();
      
      public var background:Sprite = new McMeesageBackground_01();
      
      public function MessageApply()
      {
         super();
         addChild(this.background);
         this.background.width = 300;
         addChild(this._patternSprite);
         addChild(this._patternOverSprite);
         var _loc1_:TextFormat = new TextFormat("Calibri",18,12372939,true);
         _loc1_.align = TextFormatAlign.CENTER;
         var _loc2_:Array = [new DropShadowFilter(2,90,0,1,3,3)];
         this.textField.x = this.textOffset;
         this.textField.y = this.textOffset;
         this.textField.width = this.background.width - this.textOffset * 2;
         this.textField.selectable = false;
         _loc1_.align = TextFormatAlign.CENTER;
         this.textField.wordWrap = true;
         this.textField.multiline = true;
         this.textField.autoSize = TextFieldAutoSize.LEFT;
         this.textField.defaultTextFormat = _loc1_;
         this.textField.filters = _loc2_;
         addChild(this.textField);
         addChild(noBtn);
         addChild(yesBtn);
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         if(Boolean(_data) && Boolean(this.textField))
         {
            this.textField.text = _data.text;
            addEventListener(Event.REMOVED_FROM_STAGE,this.onRemoved);
            if(_data)
            {
               if(_data.label_ok)
               {
                  yesBtn.label = _data.label_ok;
               }
               if(_data.label_cancel)
               {
                  noBtn.label = _data.label_cancel;
               }
            }
            this.updateLayout();
            this.updatePattern();
         }
      }
      
      protected function updateLayout() : void
      {
         this.background.width = Math.max(this.textField.width + this.textOffset * 2,150);
         this.background.height = Math.max(this.textField.textHeight + this.textOffset * 2 + yesBtn.height + this.offset,80);
         yesBtn.x = this.background.width / 2 - yesBtn.width - this.buttonsSpace / 2;
         yesBtn.y = this.background.height - yesBtn.height - this.offset;
         noBtn.x = this.background.width / 2 + this.buttonsSpace / 2;
         noBtn.y = yesBtn.y;
      }
      
      protected function updatePattern() : void
      {
         var _loc2_:Sprite = null;
         var _loc3_:Graphics = null;
         var _loc4_:int = 0;
         var _loc5_:int = 0;
         var _loc1_:uint = 8;
         if(Boolean(this._pattern) && Boolean(this._patternSprite))
         {
            _loc2_ = this.background;
            this._patternSprite.alpha = 0.2;
            this._patternSprite.x = _loc2_.x + _loc1_ - 1;
            this._patternSprite.y = _loc2_.y + _loc1_;
            this._patternOverSprite.x = this._patternSprite.x;
            this._patternOverSprite.y = this._patternSprite.y;
            _loc3_ = this._patternSprite.graphics;
            _loc3_.clear();
            _loc4_ = _loc2_.width - _loc1_ * 2;
            _loc5_ = _loc2_.height - _loc1_ * 2;
            _loc3_.beginBitmapFill(this._pattern,null,true,true);
            _loc3_.drawRect(0,0,_loc4_,_loc5_);
            _loc3_.endFill();
            _loc3_ = this._patternOverSprite.graphics;
            _loc3_.clear();
            _loc3_.beginFill(0,0.7);
            _loc3_.drawRect(0,0,_loc4_,_loc5_);
            _loc3_.endFill();
         }
      }
      
      override protected function ohNo(param1:ButtonEvent) : void
      {
         if(_data)
         {
            if(_data.onNo is Function)
            {
               _data.onNo();
            }
            _data.onNo = null;
            _data.onYes = null;
         }
         removeEventListener(Event.REMOVED_FROM_STAGE,this.onRemoved);
         Message.onClick(_id,"no");
         ExternalInterface.call("cancel_changes",_data.selectedIndex);
         parent.removeChild(this);
      }
      
      override protected function ohYes(param1:ButtonEvent) : void
      {
         var _loc2_:Function = null;
         removeEventListener(Event.REMOVED_FROM_STAGE,this.onRemoved);
         Message.onClick(_id,"yes",_data);
         ExternalInterface.call("accept_changes",_data.selectedIndex);
         parent.removeChild(this);
         if(_data)
         {
            _loc2_ = _data.onYes as Function;
            _data.onNo = null;
            _data.onYes = null;
            if(_loc2_ is Function)
            {
               _loc2_(_data);
            }
         }
      }
      
      protected function onRemoved(param1:Event) : void
      {
         this.ohNo(null);
      }
   }
}

