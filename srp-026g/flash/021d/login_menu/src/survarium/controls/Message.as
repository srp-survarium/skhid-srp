package survarium.controls
{
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.external.ExternalInterface;
   import flash.utils.Dictionary;
   import scaleform.gfx.FocusManager;
   import survarium.messages.SimpleMessage;
   
   public class Message
   {
      
      protected static var _backSprite:Sprite;
      
      protected static var _stage:*;
      
      protected static var _messages:Object = new Object();
      
      protected static var _instances:Dictionary = new Dictionary();
      
      protected static var _messPosX:int = 0;
      
      protected static var _messPosY:int = 0;
      
      protected static var _scaleFactorInvalidated:Boolean = false;
      
      protected static var _scaleFactor:Number = 1;
      
      public function Message()
      {
         super();
      }
      
      public static function registerBackground(param1:Class) : void
      {
         _backSprite = new param1();
      }
      
      public static function close(param1:uint) : void
      {
         if(!_instances[param1])
         {
            return;
         }
         _stage.removeChild(_instances[param1]);
         delete _instances[param1];
         handleClose();
      }
      
      public static function initStage(param1:*) : void
      {
         _stage = param1;
         _stage.stage.addEventListener(Event.RESIZE,updateBack,false,-999,true);
      }
      
      protected static function updateBack(param1:Event = null) : void
      {
         var _loc3_:* = undefined;
         var _loc4_:SimpleMessage = null;
         var _loc2_:Boolean = _scaleFactorInvalidated || Boolean(_backSprite) && (_backSprite.width != _stage.stage.stageWidth || _backSprite.height != _stage.stage.stageHeight);
         trace("Message::handleStageResize::",_scaleFactor,_loc2_);
         if(!_loc2_)
         {
            return;
         }
         _scaleFactorInvalidated = false;
         if(Boolean(_stage) && Boolean(_backSprite) && Boolean(_backSprite.parent))
         {
            _backSprite.width = _stage.stage.stageWidth;
            _backSprite.height = _stage.stage.stageHeight;
         }
         for(_loc3_ in _instances)
         {
            _loc4_ = _instances[_loc3_];
            _loc4_.scaleX = _loc4_.scaleY = _scaleFactor;
            _loc4_.y = _stage.stage.stageHeight / 2 - _loc4_.getRect(_stage).height / 2;
            _loc4_.x = _stage.stage.stageWidth / 2 - _loc4_.getRect(_stage).width / 2;
         }
      }
      
      public static function registerMessage(param1:String, param2:Class) : void
      {
         _messages[param1] = param2;
      }
      
      public static function showMessage(param1:uint, param2:String, param3:* = null, param4:Boolean = false, param5:int = -1, param6:int = -1) : *
      {
         trace("MESSAGE::showMessage::",param1,param2);
         if(!_stage)
         {
            return;
         }
         var _loc7_:Class = _messages[param2];
         if(!_loc7_ is Class)
         {
            return;
         }
         var _loc8_:* = new _loc7_();
         (_loc8_ as SimpleMessage).setMessageData(param1,param3);
         _loc8_.name = "message_" + String(param1);
         trace("sm_type",param2);
         if(param2 == "noclose" || param2 == "debug")
         {
            _loc8_.text = param3;
         }
         _instances[param1] = _loc8_;
         _loc8_.scaleX = _scaleFactor;
         _loc8_.scaleY = _scaleFactor;
         if(param5 == -1 && param6 == -1 && Boolean(_stage))
         {
            _loc8_.y = _stage.stage.stageHeight / 2 - _loc8_.getRect(_stage).height / 2;
            _loc8_.x = _stage.stage.stageWidth / 2 - _loc8_.getRect(_stage).width / 2;
         }
         else
         {
            _loc8_.x = param5;
            _loc8_.y = param6;
         }
         if(Boolean(_backSprite))
         {
            _stage.addChild(_backSprite);
         }
         _stage.addChild(_loc8_);
         _stage.tabEnabled = false;
         FocusManager.setFocus(_loc8_);
         FocusManager.setModalClip(_loc8_);
         updateBack();
         return _loc8_;
      }
      
      public static function setScaleFactor(param1:Number) : void
      {
         trace("Message::setScaleFactor::",param1);
         if(_scaleFactor == param1)
         {
            return;
         }
         _scaleFactor = param1;
         _scaleFactorInvalidated = true;
      }
      
      public static function isAnyMessage() : int
      {
         var _loc1_:* = undefined;
         var _loc2_:int = 0;
         var _loc3_:* = _instances;
         for(_loc1_ in _loc3_)
         {
            return _loc1_;
         }
         return -1;
      }
      
      protected static function handleClose() : void
      {
         var _loc1_:int = 0;
         var _loc2_:Sprite = null;
         var _loc3_:SimpleMessage = null;
         if(Boolean(_stage))
         {
            _loc1_ = isAnyMessage();
            if(_loc1_ == -1)
            {
               _loc2_ = _backSprite;
               _stage.removeChild(_backSprite);
               FocusManager.setFocus(_stage);
               FocusManager.setModalClip(_stage);
            }
            else
            {
               _stage.setChildIndex(_backSprite,0);
               _loc3_ = _instances[_loc1_];
               FocusManager.setFocus(_loc3_);
               FocusManager.setModalClip(_loc3_);
            }
         }
      }
      
      public static function onClick(param1:int, param2:String = null, param3:Object = null) : void
      {
         delete _instances[param1];
         trace("msgbox_ok_clicked::id",param1);
         handleClose();
         if(Boolean(param2) && Boolean(param3))
         {
            ExternalInterface.call("msgbox_ok_clicked",param1,param2,param3);
         }
         else if(Boolean(param2))
         {
            ExternalInterface.call("msgbox_ok_clicked",param1,param2);
         }
         else
         {
            ExternalInterface.call("msgbox_ok_clicked",param1);
         }
      }
   }
}

